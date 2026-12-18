//! Loopback source editor; isolated origin, no serving project HTML on this port.
use super::*;
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use std::{io::Write, path::PathBuf, sync::Arc};
struct Editor {
    root: PathBuf,
    reference: Option<PathBuf>,
    host: String,
    token: String,
    lock: tokio::sync::Mutex<()>,
}
fn allowed(headers: &HeaderMap, key: &str, value: &str) -> bool {
    headers.get(key).and_then(|v| v.to_str().ok()) == Some(value)
}
async fn home(State(app): State<Arc<Editor>>, headers: HeaderMap) -> Response {
    if !allowed(&headers, "host", &app.host) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    ([("content-security-policy","default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-src 'self'; frame-ancestors 'none'; base-uri 'none'"),("cache-control","no-store"),("referrer-policy","no-referrer")],Html(include_str!("../../resources/views/source-editor.html"))).into_response()
}
fn component(
    root: &std::path::Path,
    files: &mut project::Files,
    descriptor: &V,
    input: &V,
) -> Result<V> {
    let name = string(input, "name")?;
    ensure!(
        crate::sealed::identifier(name) && name.as_bytes()[0].is_ascii_alphabetic(),
        "Invalid component name"
    );
    let base = root.join("components");
    let dest = base.join(name);
    ensure!(
        !base.is_symlink() && !dest.is_symlink() && !dest.try_exists()?,
        "VERSION_CONFLICT: component already exists"
    );
    let key = format!("components/{name}/template.html");
    let meta = format!("components/{name}/component.json");
    files.insert(
        key.clone(),
        format!("<section class=\"terra-card\"><h2>{name}</h2><p></p></section>"),
    );
    files.insert(meta.clone(), json!({"name":name}).to_string());
    starter::validated(source::assemble(files, descriptor)?)?;
    let staging = root.join(".terra");
    project::mkdir(&staging)?;
    let temp = tempfile::Builder::new()
        .prefix("component-")
        .tempdir_in(staging)?;
    project::write(&temp.path().join("component.json"), &files[&meta])?;
    project::write(&temp.path().join("template.html"), &files[&key])?;
    project::mkdir(&base)?;
    let current = scan::scan(root)?.2;
    ensure!(
        current.len() + 2 == files.len()
            && current.iter().all(|(k, v)| files.get(k) == Some(v))
            && !dest.is_symlink()
            && !dest.try_exists()?,
        "VERSION_CONFLICT: project changed"
    );
    std::fs::rename(temp.path(), dest)?;
    Ok(json!({"path":key}))
}
fn draft(
    root: &std::path::Path,
    files: &mut project::Files,
    descriptor: &V,
    input: &V,
) -> Result<V> {
    let slug = string(input, "slug")?;
    ensure!(
        (1..=90).contains(&slug.len())
            && slug
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'),
        "Expected a lowercase page slug"
    );
    let title = string(input, "title")?;
    let key = format!("pages/{slug}.md");
    ensure!(!files.contains_key(&key), "VERSION_CONFLICT: page exists");
    let original = source::assemble(files, descriptor)?;
    let parent = match input.get("parent") {
        None => 1,
        Some(v) => v.as_u64().context("Expected numeric parent ID")?,
    };
    let list = original["pages"].as_array().context("Page list")?;
    let template = list
        .iter()
        .find(|p| p["id"] == parent)
        .context("Unknown parent")?["template"]
        .clone();
    let id = list
        .iter()
        .filter_map(|p| p["id"].as_u64())
        .max()
        .context("No home page")?
        .checked_add(1)
        .context("ID overflow")?;
    let meta = json!({"id":id,"parent":parent,"title":title,"slug":slug,"template":template,"menu":false,"published":false,"fields":{}});
    let raw = format!("---\n{meta:#}\n---\n");
    create_file(root, files, descriptor, &key, &raw)?;
    Ok(json!({"path":key,"id":id}))
}
fn create_file(
    root: &std::path::Path,
    files: &mut project::Files,
    descriptor: &V,
    key: &str,
    raw: &str,
) -> Result<()> {
    ensure!(!files.contains_key(key), "VERSION_CONFLICT: source exists");
    files.insert(key.to_owned(), raw.to_owned());
    starter::validated(source::assemble(files, descriptor)?)?;
    let dest = root.join(key);
    let dir = dest.parent().context("Expected source directory")?;
    project::mkdir(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(raw.as_bytes())?;
    temp.as_file().sync_all()?;
    let current = scan::scan(root)?.2;
    ensure!(
        current.len() + 1 == files.len()
            && current
                .iter()
                .all(|(name, data)| files.get(name) == Some(data)),
        "VERSION_CONFLICT: project changed"
    );
    temp.persist_noclobber(dest)?;
    Ok(())
}
fn history(root: &std::path::Path, key: &str, input: &V) -> Result<V> {
    let folder = root.join(".terra/history");
    ensure!(!folder.is_symlink(), "Unsafe history");
    if !folder.try_exists()? {
        return Ok(json!([]));
    }
    let mut rows = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let file = entry?.path();
        if file.extension().and_then(|v| v.to_str()) != Some("json") {
            continue;
        }
        let row = scan::load(&file)?;
        if row["path"] != key {
            continue;
        }
        let text = string(&row, "text")?;
        ensure!(
            assets::sha(text.as_bytes()) == row["hash"],
            "History checksum mismatch"
        );
        if input["revision"] == row["hash"] {
            return Ok(row);
        }
        let stamp = file
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.split_once('-'))
            .and_then(|(v, _)| v.parse::<u64>().ok())
            .unwrap_or_default();
        rows.push((stamp, json!({"time":stamp,"hash":row["hash"]})));
    }
    ensure!(input.get("revision").is_none(), "Unknown revision");
    rows.sort_by_key(|(stamp, _)| std::cmp::Reverse(*stamp));
    Ok(V::Array(
        rows.into_iter().take(50).map(|(_, v)| v).collect(),
    ))
}
fn update(app: &Editor, input: V) -> Result<V> {
    let root = &app.root;
    let (state, _, mut files, _) = scan::scan(root)?;
    ensure!(state["project"]["format"] == 2, "Local projects only");
    if input["op"] == "branch" {
        let other = app
            .reference
            .as_ref()
            .context("Start dev with --reference PATH")?;
        let (reference, _, remote, _) = scan::scan(other)?;
        ensure!(
            reference["project"]["format"] == 2,
            "Reference requires format 2"
        );
        if let Some(path) = input.get("path").and_then(V::as_str) {
            let left = files.get(path);
            let right = remote.get(path);
            ensure!(left.is_some() || right.is_some(), "Not an editable source");
            let (left, right) = (
                left.map_or("", String::as_str),
                right.map_or("", String::as_str),
            );
            ensure!(
                left.len() + right.len() <= 2_000_000,
                "Comparison too large"
            );
            return Ok(json!({"diff":history::diff(path,left,right)}));
        }
        let mut changes = Vec::new();
        for path in files
            .keys()
            .chain(remote.keys())
            .collect::<std::collections::BTreeSet<_>>()
        {
            let (left, right) = (files.get(path), remote.get(path));
            if left != right {
                let change = if left.is_none() {
                    "added"
                } else if right.is_none() {
                    "missing"
                } else {
                    "modified"
                };
                changes.push(json!({"path":path,"change":change}));
            }
        }
        return Ok(json!(changes));
    }
    if input["op"] == "list" {
        return Ok(json!(files.keys().collect::<Vec<_>>()));
    }
    if input["op"] == "locale" {
        let lang = string(&input, "lang")?;
        ensure!(
            lang.len() <= 16
                && lang.split('-').all(|part| !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())),
            "Invalid language code"
        );
        let key = format!("locales/{lang}.json");
        if !files.contains_key(&key) {
            create_file(root, &mut files, &state["project"], &key, "{}\n")?;
        }
        return Ok(json!({"path":key}));
    }
    if input["op"] == "models" {
        let key = "runtime.json";
        if !files.contains_key(key) {
            create_file(root, &mut files, &state["project"], key, "{}\n")?;
        }
        return Ok(json!({"path":key}));
    }
    if input["op"] == "form" {
        let name = string(&input, "name")?;
        ensure!(
            (1..=48).contains(&name.len())
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
            "Invalid form name"
        );
        let key = format!("webforms/{name}.json");
        let (message, label) = if input["ru"] == true {
            ("Спасибо!", "Электронная почта")
        } else {
            ("Thank you!", "Email")
        };
        let raw = json!({"enabled":false,"handlers":["trim"],"title":name,"message":message,"fields":[{"key":"email","kind":"email","label":label,"required":true}]});
        create_file(
            root,
            &mut files,
            &state["project"],
            &key,
            &format!("{raw:#}\n"),
        )?;
        return Ok(json!({"path":key}));
    }
    if input["op"] == "component" {
        return component(root, &mut files, &state["project"], &input);
    }
    if input["op"] == "draft" {
        return draft(root, &mut files, &state["project"], &input);
    }
    let key = if input["op"] == "read" && input.get("page_id").is_some() {
        let id = input["page_id"].as_u64().context("Invalid page ID")?;
        let mut found = None;
        for (name, text) in &files {
            if name.starts_with("pages/") && plans::parse(text)?["id"] == id {
                ensure!(found.is_none(), "VERSION_CONFLICT: duplicate page ID");
                found = Some(name.clone());
            }
        }
        found.context("VERSION_CONFLICT: page removed or ID changed")?
    } else {
        string(&input, "path")?.to_owned()
    };
    let key = key.as_str();
    let previous = files.get(key).context("Not an editable source")?.clone();
    ensure!(previous.len() <= 2_000_000, "File too large");
    let hash = assets::sha(previous.as_bytes());
    if input["op"] == "history" {
        return history(root, key, &input);
    }
    if input["op"] == "read" {
        let page = if key.starts_with("pages/") {
            plans::parse(&previous).ok().map(|p|json!({"title":p["title"],"slug":p["slug"],"content":p["content"],"id":p["id"]}))
        } else {
            None
        };
        return Ok(json!({"text":previous,"hash":hash,"page":page,"path":key}));
    }
    ensure!(
        input["op"] == "save" || input["op"] == "preview",
        "Unknown operation"
    );
    ensure!(input["hash"] == hash, "VERSION_CONFLICT: reload file");
    let rendered;
    let text = if input["page"].is_object() {
        ensure!(key.starts_with("pages/"), "Not a page");
        let mut meta = plans::parse(&previous)?;
        meta.as_object_mut().unwrap().remove("content");
        for field in ["title", "slug"] {
            meta[field] = json!(string(&input["page"], field)?)
        }
        rendered = format!("---\n{meta:#}\n---\n{}", string(&input["page"], "content")?);
        &rendered
    } else {
        string(&input, "text")?
    };
    if key.starts_with("pages/")
        && let Ok(old) = plans::parse(&previous)
    {
        ensure!(
            plans::parse(text)?["id"] == old["id"],
            "Page identity changed"
        );
    }
    ensure!(text.len() <= 2_000_000, "File too large");
    files.insert(key.to_owned(), text.to_owned());
    let site = starter::validated(source::assemble(&files, &state["project"])?)?;
    if input["op"] == "preview" {
        let id = if key.starts_with("pages/") {
            u32::try_from(plans::parse(text)?["id"].as_u64().context("Page id")?)?
        } else {
            ensure!(
                key.starts_with("templates/")
                    || key.starts_with("chunks/")
                    || key.starts_with("components/") && key.ends_with("/template.html"),
                "Expected page or layout"
            );
            u32::try_from(
                input["preview_id"]
                    .as_u64()
                    .context("Expected preview page ID")?,
            )?
        };
        let page = site.by_id(id).context("Unknown page")?;
        let mut query = crate::site::lists::PublicQuery::default();
        query.development = true;
        let output = tokio::runtime::Handle::current()
            .block_on(site.output_query(page, true, &query))
            .map_err(anyhow::Error::msg)?;
        let crate::site::Output::Html { body, .. } = output else {
            bail!("Cannot preview redirects")
        };
        return Ok(json!({"html":ammonia::clean(&body)}));
    }
    let path = root.join(key);
    let history = root.join(".terra/history");
    project::mkdir(&history)?;
    let item = history.join(format!(
        "{}-{}.json",
        crate::site::now(),
        rand::random::<u64>()
    ));
    project::write(
        &item,
        &json!({"path":key,"text":previous,"hash":hash}).to_string(),
    )?;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(text.as_bytes())?;
    tmp.as_file().sync_all()?;
    ensure!(
        scan::read(&path)? == previous,
        "VERSION_CONFLICT: file changed during save"
    );
    tmp.persist(path)?;
    Ok(json!({"hash":assets::sha(text.as_bytes()),"text":text}))
}
async fn edit(State(app): State<Arc<Editor>>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed(&headers, "host", &app.host)
        || !allowed(&headers, "origin", &format!("http://{}", app.host))
        || !allowed(&headers, "x-terra-editor", &app.token)
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(input) = serde_json::from_slice::<V>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if input["op"] == "revision" {
        let sources = watch::SOURCES.read().unwrap();
        let key = input["path"].as_str().unwrap_or("");
        let state = json!({"observed":!sources.is_null(),"hash":sources.get(key),"reference":app.reference.is_some()});
        return ([("cache-control", "no-store")], Json(state)).into_response();
    }
    let _lock = app.lock.lock().await;
    let handle = app.clone();
    match tokio::task::spawn_blocking(move || update(&handle, input)).await {
        Ok(Ok(value)) => ([("cache-control", "no-store")], Json(value)).into_response(),
        Ok(Err(err)) => {
            let msg = err.to_string();
            (
                if msg.starts_with("VERSION_CONFLICT") {
                    StatusCode::CONFLICT
                } else {
                    StatusCode::UNPROCESSABLE_ENTITY
                },
                msg,
            )
                .into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
pub(super) async fn start(root: PathBuf, reference: Option<PathBuf>) -> Result<()> {
    ensure!(
        scan::load(&root.join("terra.yaml"))?["format"] == 2,
        "Source editor requires a format 2 starter"
    );
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let host = listener.local_addr()?.to_string();
    let token = data_encoding::HEXLOWER.encode(&rand::random::<[u8; 32]>());
    eprintln!("Private editor http://{host}/#{token}");
    let state = Arc::new(Editor {
        root,
        reference,
        host,
        token,
        lock: tokio::sync::Mutex::new(()),
    });
    let app = Router::new()
        .route("/", get(home))
        .route("/source", post(edit))
        .layer(DefaultBodyLimit::max(4_000_000))
        .with_state(state);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            eprintln!("Editor stopped: {e}")
        }
    });
    Ok(())
}
