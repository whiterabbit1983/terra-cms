mod manager;
mod render;
mod site;
mod store;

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
static DB: OnceLock<Mutex<Store>> = OnceLock::new();
static KEY: OnceLock<String> = OnceLock::new();
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Default::default);

#[derive(Default)]
struct Cache {
    version: u64,
    expires: u64,
    bytes: usize,
    pages: HashMap<String, String>,
}

fn site() -> Arc<Site> {
    SITE.get().unwrap().read().unwrap().clone()
}
fn db() -> std::sync::MutexGuard<'static, Store> {
    DB.get().unwrap().lock().unwrap()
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
        self.admin() || self.role == "editor"
    }
}

fn identify(hash: &str) -> Option<User> {
    if hash == KEY.get().unwrap() {
        return Some(User {
            name: "root".into(),
            role: "admin".into(),
        });
    }
    db().account(hash)
        .ok()
        .flatten()
        .map(|(name, role)| User { name, role })
}

fn user(s: &Session) -> Option<User> {
    identify(&s.get::<String>("token")?)
}

async fn admin(s: Session) -> Response {
    let source = if let Some(u) = user(&s) {
        include_str!("../admin.html")
            .replace("__TOOLS__", include_str!("../tools.js"))
            .replace("__ROLE__", &u.role)
    } else {
        include_str!("../login.html").to_string()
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
}

async fn login(s: Session, Json(input): Json<Login>) -> laravel::Result<StatusCode> {
    let hash = digest(&input.password);
    if identify(&hash).is_none() {
        tokio::time::sleep(std::time::Duration::from_millis(650)).await;
        return Ok(StatusCode::UNAUTHORIZED);
    }
    s.regenerate()?;
    s.put("token", hash);
    Ok(StatusCode::NO_CONTENT)
}

async fn logout(s: Session) -> laravel::Result<StatusCode> {
    s.invalidate()?;
    Ok(StatusCode::NO_CONTENT)
}

async fn data(s: Session) -> Response {
    if user(&s).is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    ([("cache-control", "no-store")], Json(&*site())).into_response()
}

async fn save(s: Session, Json(mut next): Json<Site>) -> Response {
    let Some(u) = user(&s) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let old = site();
    if !u.editor() || (!u.admin() && !next.same_elements(&old)) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Err(msg) = next.validate() {
        return (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response();
    }
    if serde_json::to_vec(&next).unwrap().len() > 1_500_000 {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            "Лимит данных сайта — 1,5 МБ.",
        )
            .into_response();
    }
    let mut current = SITE.get().unwrap().write().unwrap();
    if current.version != next.version {
        return (
            StatusCode::CONFLICT,
            "Сайт изменён в другой вкладке. Обновите страницу.",
        )
            .into_response();
    }
    next.version += 1;
    if db().save(&next, &u.name).is_err() {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Не удалось записать сайт",
        )
            .into_response();
    }
    *current = Arc::new(next);
    Json(current.version).into_response()
}

#[derive(Deserialize)]
struct Preview {
    id: u32,
    site: Site,
}

async fn preview(s: Session, Json(input): Json<Preview>) -> Response {
    let Some(u) = user(&s) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !u.admin() && !input.site.same_elements(&site()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Err(msg) = input.site.validate() {
        return (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response();
    }
    let Some(p) = input.site.pages.iter().find(|p| p.id == input.id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match input.site.render(p) {
        Ok(html) => html.into_response(),
        Err(msg) => (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response(),
    }
}

async fn page(uri: Uri) -> Response {
    let current = site();
    let path = uri.path();
    let now = site::now();
    {
        let mut cache = CACHE.lock().unwrap();
        if cache.version != current.version || cache.expires <= now {
            *cache = Cache {
                version: current.version,
                expires: current.expires(),
                ..Default::default()
            };
        }
        if let Some(html) = cache.pages.get(path) {
            return Html(html.clone()).into_response();
        }
    }
    let Some(p) = current.find(path) else {
        return (StatusCode::NOT_FOUND, "Страница не найдена").into_response();
    };
    match current.render(p) {
        Ok(html) => {
            let mut cache = CACHE.lock().unwrap();
            if cache.version == current.version
                && cache.expires > site::now()
                && cache.bytes + html.len() < 32_000_000
            {
                cache.bytes += html.len();
                cache.pages.insert(path.to_owned(), html.clone());
            }
            Html(html).into_response()
        }
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Ошибка шаблона").into_response(),
    }
}

fn web(r: &mut Router) {
    r.get("/admin", admin);
    r.post("/admin/login", login);
    r.post("/admin/logout", logout);
    r.get("/admin/site", data);
    r.post("/admin/site", save);
    r.post("/admin/preview", preview);
    manager::routes(r);
    r.get("/", page);
    r.get("/{*path}", page);
}

fn main() -> ExitCode {
    let key = fs::read_to_string("storage/admin.key").expect("Сначала выполните ./setup.sh");
    assert!(key.trim().len() >= 24, "Слишком короткий ключ");
    KEY.set(digest(key.trim())).unwrap();
    let conn = rusqlite::Connection::open("storage/terra.sqlite").expect("SQLite");
    let (store, initial) = Store::init(conn, || {
        serde_json::from_slice(&fs::read("storage/site.json").expect("Нет данных сайта"))
            .expect("Ошибка JSON")
    })
    .expect("Не удалось открыть хранилище");
    initial.validate().expect("Ошибка в структуре сайта");
    DB.set(Mutex::new(store)).ok().unwrap();
    SITE.set(RwLock::new(Arc::new(initial))).ok().unwrap();
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(web);
        })
        .run()
}
