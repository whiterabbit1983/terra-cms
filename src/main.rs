mod archive;
mod audit;
mod cli;
mod comments;
mod dashboard;
mod delivery;
mod diagnostics;
mod downloads;
mod drafts;
mod files;
mod jobs;
mod manager;
mod media;
mod mfa;
mod notices;
mod packages;
mod passwords;
mod recovery;
mod registration;
mod render;
mod replica;
mod schema;
#[path = "runtime/core.rs"]
mod sealed;
mod sessions;
mod site;
mod staff;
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
    restrictions: Vec<String>,
    name: String,
    role: String,
}
impl User {
    fn allows(&self, gate: &str) -> bool {
        !self.restrictions.iter().any(|g| g == gate)
    }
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
            restrictions: vec![],
            name: "root".into(),
            role: "admin".into(),
        });
    }
    let (name, role) = db().account(hash).await.ok()??;
    if !matches!(role.as_str(), "admin" | "viewer" | "editor") && !site().has_role(&role) {
        return None;
    }
    let restrictions = if role == "admin" {
        vec![]
    } else {
        staff::access::restrictions(&name).await.ok()??
    };
    Some(User {
        name,
        role,
        restrictions,
    })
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

mod installation;
mod interface;
mod plans;
use interface::admin;

#[derive(Deserialize)]
struct Login {
    password: String,
    client_command: Option<String>,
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
    // A client-supplied label, not evidence that the actual operation succeeded.
    if let Some(label) = input.client_command.filter(|s| {
        !s.is_empty()
            && s.len() <= 80
            && s.bytes()
                .all(|c| c.is_ascii_lowercase() || matches!(c, b'.' | b'_'))
    }) && audit::event(&u.name, "manager.cli_intent", &label)
        .await
        .is_err()
    {
        let _ = sessions::end(&s, sessions::MANAGER).await;
        return Ok(StatusCode::SERVICE_UNAVAILABLE);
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
    let Ok(old) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    (
        [("cache-control", "no-store")],
        Json(old.manager_view(&u.role)),
    )
        .into_response()
}

async fn save(s: Session, Json(mut next): Json<Site>) -> Response {
    let _guard = SAVE.lock().await;
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(old) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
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
    let Ok(old) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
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
    if !old.deferred.is_empty() || !next.deferred.is_empty() {
        return Err(StatusCode::SERVICE_UNAVAILABLE.into_response());
    }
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
    if let Err(msg) = next.remember_paths(old) {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, msg).into_response());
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
    let Ok(old) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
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
    if draft.is_none() && !u.allows("direct") {
        return StatusCode::FORBIDDEN.into_response();
    }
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
    next.update_routes(old);
    let full = return_site.then(|| next.manager_view(&u.role));
    let origin = site();
    next.release_sources(old, &origin);
    next.update_sources(&origin);
    let next = Arc::new(next);
    *SITE.get().unwrap().write().unwrap() = next.clone();
    site::search::schedule();
    if let Some(full) = full {
        ([("cache-control", "no-store")], Json(full)).into_response()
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

mod public;
use public::page;

fn web(r: &mut Router) {
    r.get("/account/ready", replica::ready);
    if replica::enabled() {
        r.get("/", page);
        r.get("/{*path}", page);
        return;
    }
    r.get("/account/metrics", dashboard::metrics);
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
    r.post("/admin/v1/trash", site::table::trash);
    r.post("/admin/v1/descendants", site::table::descendants);
    r.post("/admin/v1/references", site::references::list);
    r.post("/admin/v1/incoming", site::table::incoming);
    r.post("/admin/v1/shared", site::table::shared);
    r.post("/admin/v1/composition", site::table::composition);
    r.get("/admin/v1/blocks/{id}", site::table::blocks);
    r.post("/admin/v1/proof", site::table::preview)
        .middleware(LimitBody::megabytes(2));
    r.post("/admin/v1/document", site::table::save)
        .middleware(LimitBody::megabytes(2));
    r.post("/admin/v1/views", site::table::views);
    r.post("/admin/v1/table", site::table::list)
        .middleware(LimitBody::megabytes(1));
    r.post("/admin/v1/tasks", site::grid::queue::tasks);
    r.post("/admin/v1/queue", site::grid::queue::enqueue)
        .middleware(LimitBody::megabytes(2));
    r.post("/admin/v1/grid", site::grid::manage)
        .middleware(LimitBody::megabytes(2));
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
    r.post("/admin/v1/plan", plans::review)
        .middleware(LimitBody::megabytes(16));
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
    r.post("/admin/staff", staff::manage);
    r.post("/admin/media", media::manage);
    r.post("/admin/components", site::components::manage);
    r.post("/admin/packages/provision", packages::provision::apply);
    r.post("/admin/files", files::manage);
    r.post("/admin/element", site::elements::editor::manage);
    r.get("/files/{*path}", files::serve);
    r.get("/", page);
    r.get("/{*path}", page);
}

fn main() -> ExitCode {
    if let Some(code) = cli::dispatch() {
        return code;
    }
    let _ = dotenvy::dotenv();
    if let Some(result) = installation::command() {
        return result;
    }
    replica::configure();
    if !replica::enabled() {
        media::retention();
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
    if std::env::args().nth(1).as_deref() == Some("archive") {
        let args: Vec<_> = std::env::args().skip(2).collect();
        if replica::enabled()
            || args.len() > 1
            || !(url.starts_with("postgres://") || url.starts_with("postgresql://"))
        {
            eprintln!("Offline PostgreSQL writer only: archive [approval]");
            return ExitCode::FAILURE;
        }
        return match runtime.block_on(archive::check(&url, args.first())) {
            Ok(report) => {
                println!("{report}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("Archive verification failed: {e}");
                ExitCode::FAILURE
            }
        };
    }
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
    if std::env::var("TERRA_SEARCH_WARM").as_deref() == Ok("1") {
        runtime.block_on(site::search::restore(&initial));
    }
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
        runtime.spawn(site::grid::queue::worker());
        runtime.spawn(delivery::worker(false));
        runtime.spawn(delivery::worker(true));
    }
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(web);
        })
        .run()
}
