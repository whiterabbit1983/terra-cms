mod render;
mod site;

use axum::{
    Json,
    http::{StatusCode, Uri},
    response::{Html, IntoResponse, Response},
};
use laravel::prelude::{Application, Router, Session};
use serde::Deserialize;
use site::Site;
use std::{fs, process::ExitCode, sync::OnceLock};
use tokio::sync::RwLock;

static SITE: OnceLock<RwLock<Site>> = OnceLock::new();
static KEY: OnceLock<String> = OnceLock::new();

fn site() -> &'static RwLock<Site> {
    SITE.get().unwrap()
}

fn authenticated(s: &Session) -> bool {
    s.get::<bool>("admin") == Some(true)
}

async fn admin(s: Session) -> Response {
    let source = if authenticated(&s) {
        include_str!("../admin.html")
    } else {
        include_str!("../login.html")
    };
    (
        [("cache-control", "no-store")],
        Html(source.replace("__TOKEN__", &s.token())),
    )
        .into_response()
}

#[derive(Deserialize)]
struct Login {
    password: String,
}

async fn login(s: Session, Json(input): Json<Login>) -> laravel::Result<StatusCode> {
    if input.password != *KEY.get().unwrap() {
        tokio::time::sleep(std::time::Duration::from_millis(650)).await;
        return Ok(StatusCode::UNAUTHORIZED);
    }
    s.regenerate()?;
    s.put("admin", true);
    Ok(StatusCode::NO_CONTENT)
}

async fn logout(s: Session) -> laravel::Result<StatusCode> {
    s.invalidate()?;
    Ok(StatusCode::NO_CONTENT)
}

async fn data(s: Session) -> Response {
    if !authenticated(&s) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    ([("cache-control", "no-store")], Json(&*site().read().await)).into_response()
}

async fn save(s: Session, Json(mut next): Json<Site>) -> Response {
    if !authenticated(&s) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if let Err(msg) = next.validate() {
        return (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response();
    }
    let mut current = site().write().await;
    if current.version != next.version {
        return (
            StatusCode::CONFLICT,
            "Сайт изменён в другой вкладке. Обновите страницу.",
        )
            .into_response();
    }
    next.version += 1;
    let bytes = serde_json::to_vec_pretty(&next).unwrap();
    if bytes.len() > 1_500_000 {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            "Лимит данных сайта — 1,5 МБ.",
        )
            .into_response();
    }
    if tokio::fs::write("storage/site.tmp", bytes).await.is_err()
        || tokio::fs::rename("storage/site.tmp", "storage/site.json")
            .await
            .is_err()
    {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Не удалось записать сайт",
        )
            .into_response();
    }
    *current = next;
    Json(current.version).into_response()
}

#[derive(Deserialize)]
struct Preview {
    id: u32,
    site: Site,
}

async fn preview(s: Session, Json(input): Json<Preview>) -> Response {
    if !authenticated(&s) {
        return StatusCode::UNAUTHORIZED.into_response();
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
    let db = site().read().await;
    let Some(p) = db.find(uri.path()) else {
        return (StatusCode::NOT_FOUND, "Страница не найдена").into_response();
    };
    match db.render(p) {
        Ok(html) => Html(html).into_response(),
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
    r.get("/", page);
    r.get("/{*path}", page);
}

fn main() -> ExitCode {
    let key = fs::read_to_string("storage/admin.key").expect("Сначала выполните ./setup.sh");
    assert!(key.trim().len() >= 24, "Слишком короткий ключ");
    KEY.set(key.trim().to_owned()).unwrap();
    let db: Site =
        serde_json::from_slice(&fs::read("storage/site.json").expect("Нет данных сайта"))
            .expect("Ошибка JSON");
    db.validate().expect("Ошибка в структуре сайта");
    SITE.set(RwLock::new(db)).ok().unwrap();
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(web);
        })
        .run()
}
