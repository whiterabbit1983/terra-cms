use super::*;
use axum::{
    http::{HeaderMap, StatusCode, Uri},
    response::{Html, IntoResponse, Response},
};
use std::{
    path::Path,
    sync::{Arc, RwLock},
};
async fn preview(uri: Uri, headers: HeaderMap, host: String) -> Response {
    if headers.get("host").and_then(|v| v.to_str().ok()) != Some(host.as_str()) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let generation = watch::GENERATION.load(std::sync::atomic::Ordering::Relaxed);
    if uri.path() == "/_terra/revision" {
        return ([("cache-control", "no-store")], generation.to_string()).into_response();
    }
    if let Some((mime, data)) = watch::ASSETS.read().unwrap().get(uri.path()) {
        return (
            [
                ("content-type", *mime),
                ("x-content-type-options", "nosniff"),
                ("content-security-policy", if uri.path()=="/shop"{"default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"}else{"default-src 'none'; sandbox"}),
                ("cache-control", "no-store"),
            ],
            data.clone(),
        )
            .into_response();
    }
    let site = crate::site();
    let p = if let Some(id) = uri
        .path()
        .strip_prefix("/_terra/page/")
        .and_then(|s| s.parse::<u32>().ok())
    {
        site.by_id(id)
            .filter(|p| serde_json::to_value(p).is_ok_and(|v| v["deleted"] != true))
    } else {
        site.find(uri.path())
    };
    let Some(page) = p else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut query = crate::site::lists::PublicQuery::default();
    query.development = true;
    match site.output_query(page,true,&query).await{
 Ok(crate::site::Output::Html{body,..})=>([("cache-control","no-store"),("x-content-type-options","nosniff"),("content-security-policy","default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; form-action 'none'; base-uri 'none'")],Html(format!(r#"{body}<script>
setInterval(async()=>{{try{{
 const r=await fetch('/_terra/revision',{{cache:'no-store'}});
 if(r.ok && await r.text() !== '{generation}') location.reload();
}}catch{{}}}}, 900);
</script>"#))).into_response(),
 Ok(crate::site::Output::Redirect(code,dest))=>format!("{code}: {dest}").into_response(),
 Err(e)=>(StatusCode::UNPROCESSABLE_ENTITY,e).into_response()
 }
}
pub(super) async fn serve(a: &V) -> Result<V> {
    let root = Path::new(string(a, "directory")?).canonicalize()?;
    let reference = a
        .get("reference")
        .and_then(V::as_str)
        .map(|p| Path::new(p).canonicalize())
        .transpose()?;
    if let Some(other) = &reference {
        ensure!(
            a["editor"] == true && !other.starts_with(&root) && !root.starts_with(other),
            "Use --editor with a separate reference checkout"
        );
        ensure!(
            scan::load(&other.join("terra.yaml"))?["format"] == 2,
            "Reference requires format 2"
        );
    }
    let initial = starter::load(&root)?;
    *watch::ASSETS.write().unwrap() = static_files::preview(&root)?;
    let port = a["port"]
        .as_u64()
        .and_then(|p| u16::try_from(p).ok())
        .context("Invalid port")?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let host = listener.local_addr()?.to_string();
    ensure!(
        [
            "TERRA_FILE_SOURCES",
            "TERRA_MEDIA_MOUNT",
            "TERRA_ELEMENT_ROOT",
            "TERRA_PACKAGE_CATALOG"
        ]
        .iter()
        .all(|k| env::var_os(k).is_none()),
        "Use an isolated environment without mounted sources"
    );
    // This process only handles this preview, never opens the installed writer.
    let scratch = tempfile::tempdir()?;
    let original = env::current_dir()?;
    env::set_current_dir(scratch.path())?;
    let (db, _) = crate::Store::init("sqlite::memory:", || initial.clone()).await?;
    crate::DB.set(db).ok().context("Database already open")?;
    crate::files::init();
    crate::SITE
        .set(RwLock::new(Arc::new(initial)))
        .ok()
        .context("Writer already running")?;
    if a["editor"] == true {
        editor::start(root.clone(), reference).await?
    }
    let watcher = tokio::spawn(watch::watch(root, watch::interval(a)?, true));
    eprintln!("Terra preview http://{host}/");
    let app = axum::Router::new().fallback(axum::routing::get(move |uri: Uri, h: HeaderMap| {
        preview(uri, h, host.clone())
    }));
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    watcher.abort();
    env::set_current_dir(original)?;
    Ok(json!({"stopped":true}))
}
