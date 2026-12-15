use crate::user;
use axum::{
    Json,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use cap_std::{ambient_authority, fs::Dir};
use laravel::prelude::Session;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    sync::OnceLock,
};

static LOCAL: OnceLock<Dir> = OnceLock::new();
static MOUNT: OnceLock<Dir> = OnceLock::new();
pub(crate) const LIMIT: usize = 1_000_000;
pub const UNAVAILABLE: &str = "Исходный файл недоступен или больше 1 МБ.";

pub fn init() {
    std::fs::create_dir_all("storage/public").expect("Storage unavailable");
    LOCAL
        .set(Dir::open_ambient_dir("storage/public", ambient_authority()).unwrap())
        .unwrap();
    if let Ok(root) = std::env::var("TERRA_MEDIA_MOUNT") {
        MOUNT
            .set(Dir::open_ambient_dir(root, ambient_authority()).expect("Invalid media mount"))
            .unwrap();
    }
}

fn root(source: &str) -> Option<&'static Dir> {
    match source {
        "local" => LOCAL.get(),
        "external" => MOUNT.get(),
        _ => None,
    }
}

pub(crate) fn valid(path: &str) -> bool {
    path.len() <= 512
        && path.split('/').all(|segment| {
            !segment.is_empty()
                && !segment.starts_with('.')
                && segment
                    .chars()
                    .all(|c| c.is_alphanumeric() || "-_.".contains(c))
        })
}

pub(crate) fn mime(path: &str) -> Option<&'static str> {
    Some(
        match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "pdf" => "application/pdf",
            "txt" | "html" | "htm" | "md" => "text/plain",
            "csv" => "text/csv",
            "mp3" => "audio/mpeg",
            "mp4" => "video/mp4",
            _ => return None,
        },
    )
}

#[derive(Deserialize)]
pub struct Command {
    source: String,
    path: String,
    action: String,
    #[serde(default)]
    dest: String,
    #[serde(default)]
    data: String,
}

fn execute(cmd: Command) -> io::Result<Value> {
    let fail = || io::Error::other("invalid path or operation");
    let dir = root(&cmd.source).ok_or_else(fail)?;
    let path = &cmd.path;
    if !(valid(path) || path.is_empty() && cmd.action == "list") {
        return Err(fail());
    }
    if cmd.action == "list" {
        let folder = if path.is_empty() {
            dir.try_clone()?
        } else {
            dir.open_dir(path)?
        };
        let mut items = Vec::new();
        for entry in folder.entries()? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            let kind = entry.file_type()?;
            if !valid(&name) || !(kind.is_dir() || kind.is_file() && mime(&name).is_some()) {
                continue;
            }
            items.push(json!({"name":name,"folder":kind.is_dir()}));
        }
        items.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        return Ok(json!({"items":items,"external":MOUNT.get().is_some()}));
    }
    if cmd.source != "local" {
        return Err(fail());
    }
    match cmd.action.as_str() {
        "mkdir" => dir.create_dir(path)?,
        "delete" => {
            if dir.symlink_metadata(path)?.is_dir() {
                dir.remove_dir(path)?
            } else {
                dir.remove_file(path)?
            }
        }
        "move"
            if valid(&cmd.dest)
                && !dir.exists(&cmd.dest)
                && (dir.symlink_metadata(path)?.is_dir() || mime(&cmd.dest).is_some()) =>
        {
            dir.rename(path, dir, &cmd.dest)?
        }
        "upload" if mime(path).is_some() => {
            let bytes = STANDARD.decode(cmd.data).map_err(|_| fail())?;
            if bytes.len() > LIMIT {
                return Err(fail());
            }
            let mut opts = cap_std::fs::OpenOptions::new();
            opts.create_new(true).write(true);
            dir.open_with(path, &opts)?.write_all(&bytes)?;
        }
        _ => return Err(fail()),
    }
    Ok(json!(true))
}

pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if cmd.action == "upload" && crate::packages::validate("upload", cmd.path.clone()).is_err() {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    }
    let pending = match cmd.action.as_str() {
        "list" => None,
        "mkdir" | "delete" | "move" | "upload" if cmd.source == "local" && valid(&cmd.path) => {
            let mut target = cmd.path.clone();
            if cmd.action == "move" && valid(&cmd.dest) {
                target.push_str(" → ");
                target.push_str(&cmd.dest)
            }
            let Ok(id) =
                crate::audit::start_file(&u.name, &format!("file.{}", cmd.action), &target).await
            else {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            };
            Some(id)
        }
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let result = tokio::task::spawn_blocking(move || execute(cmd)).await;
    if let Some(id) = pending
        && crate::audit::finish_file(id, matches!(result, Ok(Ok(_))))
            .await
            .is_err()
    {
        eprintln!("Failed to finalize file audit event {id}");
    }
    match result {
        Ok(Ok(value)) => Json(value).into_response(),
        _ => (
            StatusCode::BAD_REQUEST,
            "Проверьте путь, формат, размер, права и наличие файла.",
        )
            .into_response(),
    }
}

pub fn valid_source(key: &str) -> bool {
    key.split_once('/').is_some_and(|(source, path)| {
        matches!(source, "local" | "external") && valid(path) && mime(path) == Some("text/plain")
    })
}

pub async fn source(key: &str) -> Option<String> {
    if !valid_source(key) {
        return None;
    }
    let key = key.to_owned();
    tokio::task::spawn_blocking(move || {
        let (_, bytes) = read_bytes(&key, LIMIT)?;
        String::from_utf8(bytes).ok()
    })
    .await
    .ok()
    .flatten()
}

fn read_bytes(key: &str, limit: usize) -> Option<(&'static str, Vec<u8>)> {
    let (source, path) = key.split_once('/')?;
    if !valid(path) {
        return None;
    }
    let mime = mime(path)?;
    let dir = root(source)?;
    let meta = dir.symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return None;
    }
    let mut bytes = Vec::new();
    dir.open(path)
        .ok()?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= limit).then_some((mime, bytes))
}

fn read(key: &str) -> Option<Response> {
    let (mime, bytes) = read_bytes(key, 16_000_000)?;
    let disp = if mime.starts_with("image/") {
        "inline"
    } else {
        "attachment"
    };
    Some(
        (
            [
                ("content-type", mime),
                ("content-disposition", disp),
                ("x-content-type-options", "nosniff"),
                ("content-security-policy", "sandbox; default-src 'none'"),
            ],
            bytes,
        )
            .into_response(),
    )
}

pub async fn serve(Path(key): Path<String>) -> Response {
    tokio::task::spawn_blocking(move || read(&key))
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
}

#[cfg(test)]
mod tests {
    #[test]
    fn file_names() {
        assert!(!super::valid("../test"));
        assert!(!super::valid("foo/.env"));
        assert!(super::valid("архив/a-1.pdf"));
    }
}
