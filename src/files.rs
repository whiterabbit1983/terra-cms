mod bucket;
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
    collections::BTreeMap,
    io::{self, Read, Write},
    sync::OnceLock,
};

static SOURCES: OnceLock<BTreeMap<String, Source>> = OnceLock::new();
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Config {
    #[serde(default)]
    path: String,
    s3: Option<bucket::Settings>,
    #[serde(default)]
    writable: bool,
    #[serde(default)]
    readers: Vec<String>,
    #[serde(default)]
    writers: Vec<String>,
}
enum Backend {
    Folder(Dir),
    Bucket(Box<object_store::aws::AmazonS3>),
}
struct Source {
    backend: Backend,
    config: Config,
}
impl Source {
    fn rights(&self, role: &str) -> Option<bool> {
        let admin = role == "admin";
        let write =
            self.config.writable && (admin || self.config.writers.iter().any(|r| r == role));
        (admin || write || self.config.readers.iter().any(|r| r == role)).then_some(write)
    }
}
pub fn visible(role: &str) -> Value {
    let mut list = BTreeMap::new();
    for (name, source) in SOURCES.get().unwrap() {
        if let Some(write) = source.rights(role) {
            list.insert(name, write);
        }
    }
    json!(list)
}
fn source_id(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        && !matches!(name, "__proto__" | "constructor" | "prototype")
}
pub(crate) const LIMIT: usize = 1_000_000;
pub const UNAVAILABLE: &str = "Исходный файл недоступен или больше 1 МБ.";

pub fn init() {
    std::fs::create_dir_all("storage/public").expect("Storage unavailable");
    let mut configs: BTreeMap<String, Config> =
        serde_json::from_str(&std::env::var("TERRA_FILE_SOURCES").unwrap_or_else(|_| "{}".into()))
            .expect("Invalid TERRA_FILE_SOURCES");
    assert!(
        !configs.contains_key("local") && !configs.contains_key("external"),
        "Reserved file source"
    );
    configs.insert(
        "local".into(),
        Config {
            path: "storage/public".into(),
            writable: true,
            ..Default::default()
        },
    );
    if let Ok(path) = std::env::var("TERRA_MEDIA_MOUNT") {
        configs.insert(
            "external".into(),
            Config {
                path,
                ..Default::default()
            },
        );
    }
    let mut sources = BTreeMap::new();
    let mut paths: Vec<std::path::PathBuf> = vec![crate::site::elements::init()];
    let mut buckets = std::collections::BTreeSet::new();
    for (name, config) in configs {
        assert!(
            source_id(&name) && (config.writable || config.writers.is_empty()),
            "Invalid file source configuration"
        );
        if let Some(s3) = &config.s3 {
            assert!(
                config.path.is_empty()
                    && buckets.insert((
                        s3.endpoint.trim_end_matches('/').to_owned(),
                        s3.bucket.clone()
                    )),
                "Conflicting S3 source"
            );
            sources.insert(
                name,
                Source {
                    backend: Backend::Bucket(Box::new(s3.connect())),
                    config,
                },
            );
            continue;
        }
        let path = std::fs::canonicalize(&config.path).expect("Invalid media directory");
        assert!(
            !paths
                .iter()
                .any(|p| path.starts_with(p) || p.starts_with(&path)),
            "Overlapping sources"
        );
        let dir = Dir::open_ambient_dir(&path, ambient_authority()).expect("Invalid media mount");
        paths.push(path);
        sources.insert(
            name,
            Source {
                backend: Backend::Folder(dir),
                config,
            },
        );
    }
    assert!(SOURCES.set(sources).is_ok());
}

fn root(source: &str) -> Option<&'static Dir> {
    match &SOURCES.get()?.get(source)?.backend {
        Backend::Folder(dir) => Some(dir),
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
        return Ok(json!({"items":items,"external":root("external").is_some()}));
    }
    if !SOURCES.get().unwrap()[&cmd.source].config.writable {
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

/// Linux flock shared with the scheduled backup runner. Never wait on the async worker.
pub(crate) fn backup_guard() -> std::io::Result<std::fs::File> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("storage/.backup.lock")?;
    file.try_lock_shared()?;
    Ok(file)
}

pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = user(&s).await else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if !u.allows("files") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(write) = SOURCES
        .get()
        .unwrap()
        .get(&cmd.source)
        .and_then(|src| src.rights(&u.role))
    else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if cmd.action != "list" && !write {
        return StatusCode::FORBIDDEN.into_response();
    }
    if cmd.action == "upload" && crate::packages::validate("upload", cmd.path.clone()).is_err() {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    }
    let _backup = if cmd.action == "list" {
        None
    } else {
        let Ok(lock) = backup_guard() else {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                "Хранилище занято резервным копированием.",
            )
                .into_response();
        };
        Some(lock)
    };
    let pending = match cmd.action.as_str() {
        "list" => None,
        "mkdir" | "delete" | "move" | "upload" if valid(&cmd.path) => {
            let mut target = format!("{}/{}", cmd.source, cmd.path);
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
    let result = match &SOURCES.get().unwrap()[&cmd.source].backend {
        Backend::Bucket(store) => bucket::execute(store, cmd).await,
        Backend::Folder(_) => tokio::task::spawn_blocking(move || {
            let _guard = _backup;
            execute(cmd)
        })
        .await
        .unwrap_or_else(|_| Err(io::Error::other("File task failed"))),
    };
    if let Some(id) = pending
        && crate::audit::finish_file(id, result.is_ok()).await.is_err()
    {
        eprintln!("Failed to finalize file audit event {id}");
    }
    match result {
        Ok(value) => Json(value).into_response(),
        _ => (
            StatusCode::BAD_REQUEST,
            "Проверьте путь, формат, размер, права и наличие файла.",
        )
            .into_response(),
    }
}

pub fn valid_source(key: &str) -> bool {
    key.split_once('/').is_some_and(|(source, path)| {
        source_id(source) && valid(path) && mime(path) == Some("text/plain")
    })
}

pub async fn source(key: &str) -> Option<String> {
    if !valid_source(key) {
        return None;
    }
    String::from_utf8(read_bytes(key, LIMIT).await?.1).ok()
}

async fn read_bytes(key: &str, limit: usize) -> Option<(&'static str, Vec<u8>)> {
    let (source, path) = key.split_once('/')?;
    if !valid(path) {
        return None;
    }
    let mime = mime(path)?;
    let bytes = match &SOURCES.get()?.get(source)?.backend {
        Backend::Bucket(store) => bucket::get(store, path, limit).await?,
        Backend::Folder(dir) => {
            let path = path.to_owned();
            tokio::task::spawn_blocking(move || local_bytes(dir, &path, limit))
                .await
                .ok()??
        }
    };
    Some((mime, bytes))
}

fn local_bytes(dir: &Dir, path: &str, limit: usize) -> Option<Vec<u8>> {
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
    (bytes.len() <= limit).then_some(bytes)
}

async fn read(key: &str) -> Option<Response> {
    let (mime, bytes) = read_bytes(key, 16_000_000).await?;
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
    read(&key)
        .await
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
