use super::*;

async fn custom_error(current: &Site, status: StatusCode, host: &str) -> Option<Response> {
    let p = current.error_page(status.as_u16(), host)?;
    let site::Output::Html { body, .. } = current.output(p, false).await.ok()? else {
        return None;
    };
    Some((status, [("cache-control", "private, no-store")], Html(body)).into_response())
}

pub(super) async fn page(s: Session, uri: Uri, headers: axum::http::HeaderMap) -> Response {
    if replica::enabled() && replica::refresh().await.is_err() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [("cache-control", "no-store")],
        )
            .into_response();
    }
    let response = public_page(s, uri, headers).await;
    dashboard::response(response.status().as_u16());
    response
}

async fn public_page(s: Session, uri: Uri, headers: axum::http::HeaderMap) -> Response {
    let Ok(visitor) = (if replica::enabled() {
        Ok(None)
    } else {
        visitors::current(&s).await
    }) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let committed = site();
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let path = uri.path();
    if matches!(path, "/sitemap.xml" | "/robots.txt")
        && let Some(response) = committed.crawler(&host, path)
    {
        return response;
    }
    let generation = packages::generation();
    let cache_key = format!("{host}\0{path}");
    let started = site::now();
    let shared = visitor.is_none() && uri.query().is_none();
    if shared {
        let mut cache = CACHE.lock().unwrap();
        if cache.version != committed.version
            || cache.generation != generation
            || cache.expires <= started
            || cache.started > started
        {
            *cache = Cache {
                version: committed.version,
                generation,
                started,
                expires: committed.expires(started),
                ..Default::default()
            };
        }
        if let Some((format, html, until, mime)) = cache.pages.get(&cache_key) {
            if *until > started {
                dashboard::hit();
                return rendered(*format, html.clone(), mime);
            }
            cache.bytes -= html.len() + cache_key.len() + 128 + mime.len();
            cache.pages.remove(&cache_key);
        }
    }
    let current = committed.public_view(visitor.as_ref().map(|v| v.groups.as_slice()));
    let Some(p) = current.find_host(path, &host) else {
        if committed.find_host(path, &host).is_some() {
            let status = if visitor.is_some() {
                StatusCode::FORBIDDEN
            } else {
                StatusCode::UNAUTHORIZED
            };
            if status == StatusCode::FORBIDDEN
                && let Some(error) = custom_error(&current, status, &host).await
            {
                return error;
            }
            return visitors::screen(&s, visitor.as_ref(), status, false);
        }
        if let Some((code, url)) = current.redirect(path, &host) {
            return (
                StatusCode::from_u16(code).unwrap(),
                [
                    ("location", url.as_str()),
                    ("cache-control", "private, no-store"),
                ],
            )
                .into_response();
        }
        return custom_error(&current, StatusCode::NOT_FOUND, &host)
            .await
            .unwrap_or_else(|| {
                (
                    StatusCode::NOT_FOUND,
                    [("cache-control", "private, no-store")],
                    "Страница не найдена",
                )
                    .into_response()
            });
    };
    let mut query = axum::extract::Query::<site::lists::PublicQuery>::try_from_uri(&uri)
        .map(|q| q.0)
        .unwrap_or_default();
    query.csrf = s.token();
    query.shared = shared && p.cache_seconds.is_none();
    if current.comments_enabled(p) {
        let Ok(html) = comments::html(p.id, visitor.is_some(), &query.csrf).await else {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        };
        query.comments = html;
    }
    let mut response = deliver(&current, p, cache_key, shared, generation, started, &query).await;
    if matches!(
        response.status(),
        StatusCode::NOT_FOUND | StatusCode::INTERNAL_SERVER_ERROR
    ) && let Some(error) = custom_error(&current, response.status(), &host).await
    {
        return error;
    }
    response.headers_mut().insert(
        "cache-control",
        axum::http::HeaderValue::from_static("private, no-store"),
    );
    response
}

fn rendered(format: site::routes::Format, body: axum::body::Bytes, mime: &str) -> Response {
    let mut response = (
        [
            (
                "content-type",
                if mime.is_empty() { format.mime() } else { mime },
            ),
            ("cache-control", "private, no-store"),
            ("x-content-type-options", "nosniff"),
        ],
        body,
    )
        .into_response();
    if !matches!(
        format,
        site::routes::Format::Default | site::routes::Format::Html
    ) {
        response.headers_mut().insert(
            "content-security-policy",
            axum::http::HeaderValue::from_static("default-src 'none'; sandbox"),
        );
    }
    response
}

async fn deliver(
    current: &Site,
    p: &site::Page,
    cache_key: String,
    shared: bool,
    generation: u64,
    started: u64,
    query: &site::lists::PublicQuery,
) -> Response {
    match current.output_query(p, false, query).await {
        Ok(site::Output::Redirect(code, dest)) => (
            StatusCode::from_u16(code).unwrap(),
            [
                ("location", dest),
                ("cache-control", "no-store".to_string()),
            ],
        )
            .into_response(),
        Ok(site::Output::Html {
            body: html,
            cacheable,
        }) => {
            if !shared || !cacheable || p.cache_seconds == Some(0) {
                return rendered(p.format, html.into(), &p.mime);
            }
            let html = axum::body::Bytes::from(html);
            let mut cache = CACHE.lock().unwrap();
            let size = html.len() + cache_key.len() + 128 + p.mime.len();
            if cache.version == current.version
                && cache.generation == generation
                && cache.started <= started
                && cache.expires > site::now()
                && cache.bytes + size < 32_000_000
                && !cache.pages.contains_key(&cache_key)
            {
                cache.bytes += size;
                let until = p
                    .cache_seconds
                    .map_or(u64::MAX, |seconds| started + u64::from(seconds));
                cache
                    .pages
                    .insert(cache_key, (p.format, html.clone(), until, p.mime.clone()));
            }
            rendered(p.format, html, &p.mime)
        }
        Err(msg) => {
            diagnostics::report("render", p.id, current.version, msg).await;
            if msg == files::UNAVAILABLE {
                (StatusCode::NOT_FOUND, "Страница не найдена").into_response()
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, "Ошибка шаблона").into_response()
            }
        }
    }
}
