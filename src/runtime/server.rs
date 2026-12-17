use crate::{PROFILE, core};
use anyhow::{Result, ensure};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::get,
};
use std::{collections::BTreeMap, env, fs, sync::Arc};
type Pages = Arc<BTreeMap<String, (String, Bytes)>>;
async fn page(State(pages): State<Pages>, uri: Uri) -> Response {
    let Some((mime, bytes)) = pages.get(uri.path()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    ([("content-type",mime.as_str()),("x-content-type-options","nosniff"),("referrer-policy","no-referrer"),("content-security-policy","default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'")],bytes.clone()).into_response()
}
pub async fn run() -> Result<()> {
    ensure!(env::args_os().count() == 1, "Runtime accepts no commands");
    let key = data_encoding::HEXLOWER.decode(env::var("TERRA_VERIFY_KEY")?.as_bytes())?;
    let binary = env::current_exe()?;
    ensure!(
        binary.metadata()?.len() <= core::MAX,
        "Oversized application"
    );
    let release = core::verify(&fs::read(binary)?, &key, &env::var("TERRA_SITE_ID")?)?;
    ensure!(release.profile == PROFILE, "Runtime profile mismatch");
    let mut pages = BTreeMap::new();
    for (path, r) in release.resources {
        pages.insert(
            path,
            (
                r.mime,
                Bytes::from(data_encoding::BASE64.decode(r.body.as_bytes())?),
            ),
        );
    }
    let routes = Router::new()
        .route("/healthz", get(|| async { StatusCode::NO_CONTENT }))
        .fallback(get(page))
        .with_state(Arc::new(pages));
    let routes = crate::extend(routes, &release.site).await?;
    let port = env::var("TERRA_PORT")
        .unwrap_or_else(|_| "8000".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    eprintln!(
        "Terra {PROFILE} {} {} http://{}",
        release.site,
        release.sequence,
        listener.local_addr()?
    );
    axum::serve(listener, routes).await?;
    Ok(())
}
