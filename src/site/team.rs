//! Short cooperative account leases on the authoritative writer.
use super::Site;
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

type Leases = HashMap<u32, (String, Instant)>;
type Presence = HashMap<(u32, String), Instant>;
static HERE: LazyLock<Mutex<Presence>> = LazyLock::new(Default::default);
static LOCKS: LazyLock<Mutex<Leases>> = LazyLock::new(Default::default);
fn active() -> std::sync::MutexGuard<'static, Leases> {
    let mut locks = LOCKS.lock().unwrap();
    locks.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(300));
    locks
}
pub fn forget(name: &str) {
    HERE.lock().unwrap().retain(|(_, owner), _| owner != name);
    active().retain(|_, (owner, _)| name != owner)
}
pub fn blocked(page: u32, name: &str) -> bool {
    active().get(&page).is_some_and(|(owner, _)| owner != name)
}
pub fn conflict(old: &Site, next: &Site, name: &str) -> bool {
    active()
        .iter()
        .any(|(id, (owner, _))| owner != name && old.by_id(*id) != next.by_id(*id))
}
#[derive(Deserialize)]
pub struct Request {
    page: u32,
    action: String,
}
pub async fn manage(s: Session, Json(req): Json<Request>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(u) = crate::user(&s).await.filter(|u| u.editor()) else {
        return Code::FORBIDDEN.into_response();
    };
    let id = req.page;
    if !crate::site().can_draft(&u.role, id) {
        return Code::NOT_FOUND.into_response();
    }
    let mut locks = active();
    let other = locks.get(&id).is_some_and(|(owner, _)| owner != &u.name);
    match req.action.as_str() {
        "status" | "present" => {}
        "lock" if !other => {
            if locks.len() >= 1024 && !locks.contains_key(&id) {
                return Code::TOO_MANY_REQUESTS.into_response();
            }
            locks.insert(id, (u.name.clone(), Instant::now()));
        }
        "unlock" if !other || u.admin() => {
            locks.remove(&id);
        }
        "lock" | "unlock" => return Code::LOCKED.into_response(),
        _ => return Code::BAD_REQUEST.into_response(),
    }
    let mut here = HERE.lock().unwrap();
    here.retain(|_, at| at.elapsed() < Duration::from_secs(75));
    if req.action == "present" && here.len() < 4096 {
        here.insert((id, u.name.clone()), Instant::now());
    }
    let mut editors: Vec<_> = here
        .keys()
        .filter(|(p, name)| *p == id && name != &u.name)
        .map(|(_, name)| name)
        .collect();
    editors.sort();
    editors.truncate(50);
    let lease=locks.get(&id).map(|(owner,at)|serde_json::json!({"owner":owner,"mine":owner==&u.name,"seconds":300-at.elapsed().as_secs().min(300)}));
    (
        [("cache-control", "no-store")],
        Json(serde_json::json!({"lease":lease,"editors":editors})),
    )
        .into_response()
}
