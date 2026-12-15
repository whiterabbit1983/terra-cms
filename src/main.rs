mod audit;
mod comments;
mod dashboard;
mod delivery;
mod diagnostics;
mod downloads;
mod drafts;
mod files;
mod jobs;
mod manager;
mod mfa;
mod notices;
mod packages;
mod passwords;
mod recovery;
mod registration;
mod render;
mod replica;
mod schema;
mod sessions;
mod site;
mod store;
mod tags;
mod thumbnails;
mod visitors;
mod webforms;
mod webhook;

use axum::{
    Json,
    http::{StatusCode, Uri},
    response::{Html, IntoResponse, Response},
};
use laravel::prelude::{Application, Router, Session};
use serde::Deserialize;
use site::Site;
use std::{
    collections::HashMap,
    fs,
    process::ExitCode,
    sync::{Arc, LazyLock, Mutex, OnceLock, RwLock},
};
use store::{Store, digest};

static SITE: OnceLock<RwLock<Arc<Site>>> = OnceLock::new();
static DB: OnceLock<Store> = OnceLock::new();
static SAVE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static KEY: OnceLock<String> = OnceLock::new();
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Default::default);

#[derive(Default)]
struct Cache {
    version: u64,
    expires: u64,
    bytes: usize,
    pages: HashMap<String, (site::routes::Format, axum::body::Bytes, u64, String)>,
    generation: u64,
    started: u64,
}

fn site() -> Arc<Site> {
    SITE.get().unwrap().read().unwrap().clone()
}
fn db() -> &'static Store {
    DB.get().unwrap()
}

struct User {
    name: String,
    role: String,
}
impl User {
    fn admin(&self) -> bool {
        self.role == "admin"
    }
    fn editor(&self) -> bool {
        self.admin() || self.role == "editor" || site().policy(&self.role, "edit")
    }
}

async fn identify(hash: &str) -> Option<User> {
    if hash == KEY.get().unwrap() {
        return Some(User {
            name: "root".into(),
            role: "admin".into(),
        });
    }
    db().account(hash)
        .await
        .ok()
        .flatten()
        .filter(|(_, r)| matches!(r.as_str(), "admin" | "viewer" | "editor") || site().has_role(r))
        .map(|(name, role)| User { name, role })
}

async fn manager_identity(s: &Session) -> Option<User> {
    identify(&sessions::credential(s, sessions::MANAGER).await.ok()??).await
}
async fn user(s: &Session) -> Option<User> {
    let u = manager_identity(s).await?;
    if mfa::required(&u.role) && s.get::<bool>("manager_second_factor") != Some(true) {
        return None;
    }
    Some(u)
}

async fn admin(s: Session, uri: Uri) -> Response {
    let source = if let Some(u) = user(&s).await {
        if uri.query() == Some("sections") {
            if !u.admin() {
                return StatusCode::FORBIDDEN.into_response();
            }
            include_str!("../resources/views/sections.html")
                .replace("__STYLE__", include_str!("../resources/css/sections.css"))
                .replace(
                    "__SECTION__",
                    include_str!("../resources/js/manager/section.js"),
                )
        } else if uri.query() == Some("elements") {
            include_str!("../resources/views/elements.html")
                .replace("__STYLE__", include_str!("../resources/css/elements.css"))
                .replace("__CODE__", include_str!("../resources/js/manager/code.js"))
                .replace(
                    "__LINES__",
                    include_str!("../resources/js/manager/lines.js"),
                )
        } else if uri.query() == Some("tree") || (uri.query().is_none() && site().pages.len() > 250)
        {
            include_str!("../resources/views/tree.html")
                .replace("__STYLE__", include_str!("../resources/css/tree.css"))
        } else {
            include_str!("../resources/views/admin.html").replace("__STYLE__",include_str!("../resources/css/admin.css"))
            .replace("__TABS__",include_str!("../resources/js/manager/tabs.js"))
            .replace("__CANVAS__",include_str!("../resources/js/manager/canvas.js"))
            .replace("__AUDIT__", include_str!("../resources/js/manager/audit.js"))
            .replace("__REVISIONS__", concat!(include_str!("../resources/js/manager/lines.js"),"\n",include_str!("../resources/js/manager/revisions.js")))
            .replace("__DASHBOARD__", include_str!("../resources/js/manager/dashboard.js"))
            .replace("__DRAFTS__", include_str!("../resources/js/manager/drafts.js"))
            .replace("__TEAM__", concat!(include_str!("../resources/js/manager/team.js"),"\n",include_str!("../resources/js/manager/profiles.js"),"\n",include_str!("../resources/js/manager/contexts.js"),"\n",include_str!("../resources/js/manager/customize.js")))
            .replace("__WEBFORMS__",include_str!("../resources/js/manager/webforms.js"))
            .replace("__WORKSPACE__", concat!(include_str!("../resources/js/manager/content.js"),"\n",concat!(include_str!("../resources/js/manager/workspace.js"),"\n",include_str!("../resources/js/manager/sources.js"),"\n",include_str!("../resources/js/manager/editorial.js"),"\n",include_str!("../resources/js/manager/collections.js"))))
            .replace("__MORE__", include_str!("../resources/js/manager/more.js"))
            .replace("__TOOLS__", concat!(include_str!("../resources/js/manager/section.js"),"\n",concat!(include_str!("../resources/js/manager/tools.js"),"\n",include_str!("../resources/js/manager/blocks.js"),"\n",include_str!("../resources/js/manager/fields.js"),"\n",include_str!("../resources/js/manager/page.js"))))
            .replace("__MFA__",if mfa::enabled(){r#"<button onclick="window.open('/account/mfa?manager','_blank','noopener')">Двойная проверка</button>"#}else{""})
            .replace("__OWNER__", if u.name == "root" { "true" } else { "false" })
            .replace("__FILE_SOURCES__", &files::visible(&u.role).to_string())
            .replace(
                "__MAIL_ENABLED__",
                if recovery::configured() {
                    "true"
                } else {
                    "false"
                },
            )
            .replace(
                "__ELEMENT_WRITE__",
                if site::elements::editor::enabled() {
                    "true"
                } else {
                    "false"
                },
            )
            .replace("__ROLE__", &u.role)
        }
    } else {
        include_str!("../resources/views/login.html")
            .replace("__STYLE__", include_str!("../resources/css/login.css"))
            .replace(
                "__MAIL__",
                if recovery::configured() {
                    r#"<a href="/account/recovery?manager">Забыли пароль?</a>"#
                } else {
                    ""
                },
            )
    };
    (
        [("cache-control", "no-store"), ("x-frame-options", "DENY")],
        Html(source.replace("__TOKEN__", &s.token())),
    )
        .into_response()
}

#[derive(Deserialize)]
struct Login {
    password: String,
    #[serde(default)]
    code: String,
}

async fn login(s: Session, Json(input): Json<Login>) -> laravel::Result<StatusCode> {
    let hash = digest(&input.password);
    let Some(u) = identify(&hash).await else {
        tokio::time::sleep(std::time::Duration::from_millis(650)).await;
        return Ok(StatusCode::UNAUTHORIZED);
    };
    let _guard = recovery::LOCK.lock().await;
    if identify(&hash).await.is_none() || !mfa::login(sessions::MANAGER, &u.name, &input.code).await
    {
        return Ok(StatusCode::UNAUTHORIZED);
    }
    let Ok(factor) = mfa::enrolled(&u.name).await else {
        return Ok(StatusCode::SERVICE_UNAVAILABLE);
    };
    s.regenerate()?;
    s.put("manager_second_factor", factor);
    if sessions::start(&s, sessions::MANAGER, &u.name, hash)
        .await
        .is_err()
    {
        return Ok(StatusCode::SERVICE_UNAVAILABLE);
    }

    if mfa::required(&u.role) && !factor {
        return Ok(StatusCode::ACCEPTED);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn logout(s: Session) -> laravel::Result<StatusCode> {
    if let Some(u) = user(&s).await
        && audit::event(&u.name, "manager.logout", "admin")
            .await
            .is_err()
    {
        eprintln!("Failed to record manager logout");
    }
    if sessions::end(&s, sessions::MANAGER).await.is_err() {
        eprintln!("Session registry unavailable")
    }
    s.regenerate()?;
    Ok(StatusCode::NO_CONTENT)
}

async fn data(s: Session) -> Response {
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    (
        [("cache-control", "no-store")],
        Json(site().manager_view(&u.role)),
    )
        .into_response()
}

async fn save(s: Session, Json(mut next): Json<Site>) -> Response {
    let _guard = SAVE.lock().await;
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let old = site();
    if !u.editor()
        || (!u.admin()
            && (!old.restore_sources(&mut next, &u.role)
                || !old.restore_masked(&mut next, &u.role)))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    commit(&u, &old, next, false).await
}

async fn save_resources(s: Session, Json(req): Json<site::resources::Request>) -> Response {
    write_resources(s, req, true).await
}

async fn write_resources(s: Session, req: site::resources::Request, manager: bool) -> Response {
    use site::resources::Operation;
    let _guard = SAVE.lock().await;
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !u.editor() {
        return StatusCode::FORBIDDEN.into_response();
    }
    let old = site();
    if !manager && !old.api_scope(&u.role, &req.operation) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if old.version != req.version {
        let mut safe = false;
        if let Operation::Save {
            page,
            allow_rebase: true,
        } = &req.operation
            && manager
            && let Ok(base) = db().revision(req.version).await
        {
            safe = old.can_rebase(&base, page.id);
        }
        if !safe {
            return (StatusCode::CONFLICT,"Конфликт версий. Правки остались в редакторе. Скопируйте их перед обновлением страницы.").into_response();
        }
    }
    if let Operation::Tv { ids, .. } = &req.operation
        && !ids.iter().all(|id| old.can_draft(&u.role, *id))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Operation::Place { id, target, .. } = &req.operation
        && !u.admin()
        && ((!old.policy(&u.role, "publish") && u.role != "editor")
            || !old.can_draft(&u.role, *id)
            || !old.can_draft(&u.role, *target))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut next = (*old).clone();
    if let Err(e) = next.apply_resources(req.operation) {
        return (StatusCode::UNPROCESSABLE_ENTITY, e).into_response();
    }
    commit(&u, &old, next, manager).await
}

// Both write paths hold SAVE across validation, hooks and persistence.
async fn commit(u: &User, old: &Site, next: Site, return_site: bool) -> Response {
    commit_with_draft(u, old, next, return_site, None).await
}
async fn prepare_commit(u: &User, old: &Site, next: &mut Site) -> Result<(), Response> {
    if site::team::conflict(old, next, &u.name) {
        return Err((
            StatusCode::LOCKED,
            "Документ заблокирован другим сотрудником",
        )
            .into_response());
    }
    if let Err(msg) = next.validate_change(old) {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, msg).into_response());
    }
    if !u.admin() && !old.permits(next, &u.role) {
        return Err((
            StatusCode::FORBIDDEN,
            "Нет прав на изменение этой группы ресурсов",
        )
            .into_response());
    }
    if !u.admin()
        && let Err(msg) = old.check_forms(next, &u.role)
    {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, msg).into_response());
    }
    if old.version != next.version {
        return Err((
            StatusCode::CONFLICT,
            "Сайт изменён в другой вкладке. Обновите страницу.",
        )
            .into_response());
    }
    if let Err(msg) = next.bindings(None).await {
        diagnostics::report("elements", 0, old.version, msg).await;
        return Err((StatusCode::UNPROCESSABLE_ENTITY, msg).into_response());
    }
    next.version += 1;
    if let Err(msg) = old
        .events(next)
        .and_then(|_| packages::validate_lazy("save", || serde_json::to_string(next).unwrap()))
    {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, msg).into_response());
    }

    Ok(())
}

async fn preflight(s: Session, Json(mut proposed): Json<Site>) -> Response {
    let _guard = SAVE.lock().await;
    let Some(u) = user(&s).await.filter(User::admin) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let old = site();
    if let Err(response) = prepare_commit(&u, &old, &mut proposed).await {
        return response;
    }
    let changes = old.audit_changes(&proposed);
    let count = changes.len();
    let routes = proposed.link_audit();
    ([("cache-control","no-store")],Json(serde_json::json!({"version":old.version,"count":count,"changes":changes.into_iter().take(200).collect::<Vec<_>>(),"routes":routes["routes"]}))).into_response()
}

async fn commit_with_draft(
    u: &User,
    old: &Site,
    mut next: Site,
    return_site: bool,
    draft: Option<u32>,
) -> Response {
    if draft.is_none() && !site::editorial::direct_allowed(old, &next, &u.role) {
        return (StatusCode::FORBIDDEN,"Для опубликованных страниц нужна согласованная рабочая версия. Публикацию новых страниц и правки элементов поручите администратору.").into_response();
    }
    if let Err(response) = prepare_commit(u, old, &mut next).await {
        return response;
    }
    if db().save(old, &mut next, &u.name, draft).await.is_err() {
        diagnostics::report("storage", 0, old.version, "Не удалось записать сайт").await;
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Не удалось записать сайт",
        )
            .into_response();
    }
    next.update_index(old);
    next.prepare_routes();
    let next = Arc::new(next);
    *SITE.get().unwrap().write().unwrap() = next.clone();
    site::search::schedule();
    if return_site {
        (
            [("cache-control", "no-store")],
            Json(next.manager_view(&u.role)),
        )
            .into_response()
    } else {
        Json(next.version).into_response()
    }
}

#[derive(Deserialize)]
struct Preview {
    id: u32,
    site: Site,
}

async fn preview(s: Session, Json(mut input): Json<Preview>) -> Response {
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !u.admin() && !site().restore_sources(&mut input.site, &u.role) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Err(msg) = input.site.validate() {
        return (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response();
    }
    let Some(p) = input.site.pages.iter().find(|p| p.id == input.id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match input.site.output(p, true).await {
        Ok(site::Output::Html { body, .. }) => {
            if matches!(
                p.format,
                site::routes::Format::Default | site::routes::Format::Html
            ) {
                body.into_response()
            } else {
                format!("<pre>{}</pre>", render::escape(&body)).into_response()
            }
        }
        Ok(site::Output::Redirect(code, dest)) => format!(
            "<p>Перенаправление {code} → <code>{}</code></p>",
            render::escape(&dest)
        )
        .into_response(),
        Err(msg) => {
            diagnostics::report("preview", p.id, input.site.version, msg).await;
            (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response()
        }
    }
}

async fn custom_error(current: &Site, status: StatusCode, host: &str) -> Option<Response> {
    let p = current.error_page(status.as_u16(), host)?;
    let site::Output::Html { body, .. } = current.output(p, false).await.ok()? else {
        return None;
    };
    Some((status, [("cache-control", "private, no-store")], Html(body)).into_response())
}

async fn page(s: Session, uri: Uri, headers: axum::http::HeaderMap) -> Response {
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

fn web(r: &mut Router) {
    if replica::enabled() {
        r.get("/", page);
        r.get("/{*path}", page);
        return;
    }
    r.get("/admin", admin);
    r.post("/admin/login", login);
    r.post("/admin/logout", logout);
    r.post("/admin/sessions", sessions::manage);
    r.post("/admin/audit", audit::search);
    r.post("/admin/jobs", jobs::manage);
    r.post("/admin/deliveries", delivery::manage);
    r.post("/admin/diagnostics", diagnostics::manage);
    r.get("/admin/site", data);
    site::management::routes(r);
    r.post("/admin/v1/branches", site::branches::manage)
        .middleware(LimitBody::megabytes(10));
    r.post("/admin/v1/transfer", site::transfer::manage)
        .middleware(LimitBody::megabytes(16));
    use laravel::http::middleware::LimitBody;
    r.post("/admin/desk", site::team::desk);
    r.post("/admin/team", site::team::manage);
    r.post("/admin/notices", notices::manage)
        .middleware(LimitBody::megabytes(1));
    r.post("/admin/editorial", site::editorial::manage)
        .middleware(LimitBody::megabytes(2));
    r.post("/admin/drafts", drafts::manage)
        .middleware(LimitBody::megabytes(2));
    r.post("/admin/preflight", preflight)
        .middleware(LimitBody::megabytes(16));
    r.post("/admin/site", save)
        .middleware(LimitBody::megabytes(16));
    r.post("/admin/resources", save_resources)
        .middleware(LimitBody::megabytes(16));
    r.post("/admin/preview", preview)
        .middleware(LimitBody::megabytes(16));
    manager::routes(r);
    visitors::routes(r);
    webforms::routes(r);
    comments::routes(r);
    passwords::routes(r);
    registration::routes(r);
    recovery::routes(r);
    mfa::routes(r);
    downloads::routes(r);
    r.post("/admin/packages", packages::manage);
    r.post("/admin/packages/provision", packages::provision::apply);
    r.post("/admin/files", files::manage);
    r.post("/admin/element", site::elements::editor::manage);
    r.get("/files/{*path}", files::serve);
    r.get("/", page);
    r.get("/{*path}", page);
}

fn main() -> ExitCode {
    let _ = dotenvy::dotenv();
    replica::configure();
    if !replica::enabled() {
        let key = fs::read_to_string("storage/admin.key").expect("Сначала выполните ./setup.sh");
        assert!(key.trim().len() >= 24, "Слишком короткий ключ");
        KEY.set(digest(key.trim())).unwrap();
    }
    let url = std::env::var("TERRA_DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://storage/terra.sqlite?mode=rwc".into());
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    if std::env::args().nth(1).as_deref() == Some("schema") {
        let args: Vec<_> = std::env::args().skip(2).collect();
        if args.len() != 1 || replica::enabled() {
            eprintln!("Usage on writer: schema plan|check|apply");
            return ExitCode::FAILURE;
        }
        return match runtime.block_on(schema::command(&url, &args[0])) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Schema: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let (store, mut initial) = if replica::enabled() {
        runtime.block_on(replica::attach(&url))
    } else {
        runtime.block_on(Store::init(&url, || {
            serde_json::from_slice(&fs::read("storage/site.json").expect("Нет данных сайта"))
                .expect("Ошибка JSON")
        }))
    }
    .expect("Не удалось открыть хранилище");
    initial.validate().expect("Ошибка в структуре сайта");
    initial.prepare_routes();
    DB.set(store).ok().unwrap();
    if !replica::enabled() {
        runtime
            .block_on(packages::load())
            .expect("Ошибка загрузки пакетов");
        site::editorial::configure();
        mfa::configure();
        recovery::configure();
        webhook::configure();
    }
    files::init();
    SITE.set(RwLock::new(Arc::new(initial))).ok().unwrap();
    if std::env::var("TERRA_SEARCH_WARM").as_deref() == Ok("1") {
        runtime.spawn(site::search::worker());
    }
    if !replica::enabled()
        && std::env::args().nth(1).is_none_or(|cmd| cmd == "serve")
        && !std::env::args().any(|arg| matches!(arg.as_str(), "--help" | "-h"))
    {
        runtime.spawn(jobs::worker());
        runtime.spawn(delivery::worker());
    }
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(web);
        })
        .run()
}
