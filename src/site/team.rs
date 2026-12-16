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

#[derive(Deserialize, serde::Serialize)]
#[serde(tag = "tab", content = "key", rename_all = "snake_case")]
pub enum Target {
    Pages(u32),
    Tools(String),
    Templates(String),
    Chunks(String),
    Snippets(String),
    Plugins(String),
    Settings(String),
}
impl Target {
    fn accessible(&self, site: &Site, u: &crate::User) -> bool {
        match self {
            Self::Tools(k) => {
                k != "clear"
                    && k.bytes().all(|b| b.is_ascii_alphabetic())
                    && include_str!("../../resources/views/admin.html")
                        .contains(&format!("data-tool=\"{k}\""))
            }
            Self::Pages(id) => site
                .by_id(*id)
                .is_some_and(|p| !p.deleted && site.readable(&u.role, p)),
            Self::Templates(k) => u.admin() && site.templates.contains_key(k),
            Self::Chunks(k) => u.admin() && site.chunks.contains_key(k),
            Self::Snippets(k) => u.admin() && site.snippets.contains_key(k),
            Self::Plugins(k) => u.admin() && site.plugins.contains_key(k),
            Self::Settings(k) => u.admin() && site.settings.contains_key(k),
        }
    }
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Desk {
    Prefer {
        attribute: String,
        choice: String,
    },
    Read {
        #[serde(default)]
        group: Group,
    },
    Save {
        tabs: Vec<Target>,
        #[serde(default)]
        group: Group,
    },
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    #[default]
    Open,
    Favorites,
    Recent,
}
impl Group {
    fn start(&self) -> i64 {
        match self {
            Self::Open => 0,
            Self::Favorites => 16,
            Self::Recent => 32,
        }
    }
}
#[test]
fn table_preferences_are_script_safe() {
    assert!(valid_choice("grid1", "%7B%22q%22%3A%22%22%7D"));
    assert!(!valid_choice("grid4", "x"));
    assert!(!valid_choice("grid2", "</script>"));
    assert!(!valid_choice("grid3", &"a".repeat(8193)));
}
fn valid_choice(key: &str, value: &str) -> bool {
    if matches!(key, "grid1" | "grid2" | "grid3") {
        // Preferences are embedded in an inline script. Accept only URI component bytes.
        return value.len() <= 8192
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.!~*'()%".contains(&b));
    }
    matches!(
        (key, value),
        ("recent", "on" | "off")
            | ("language", "ru" | "en")
            | ("sidebar", "open" | "closed")
            | ("layout", "left" | "wide" | "right" | "right-wide")
            | ("theme", "light" | "dark")
    )
}
pub async fn preferences(name: &str) -> HashMap<String, String> {
    sqlx::query_as::<_, (String, String)>(
        "SELECT attribute,choice FROM manager_preferences WHERE owner=$1",
    )
    .bind(name)
    .fetch_all(&crate::db().0)
    .await
    .unwrap_or_default()
    .into_iter()
    .filter(|(k, v)| valid_choice(k, v))
    .collect()
}
async fn personal(s: Session, cmd: Desk) -> sqlx::Result<Response> {
    let _guard = crate::SAVE.lock().await;
    let _accounts = crate::recovery::LOCK.lock().await;
    let Some(u) = crate::user(&s).await else {
        return Ok(Code::UNAUTHORIZED.into_response());
    };
    let site = crate::site();
    let mut tx = crate::db().0.begin().await?;
    let data = match cmd {
        Desk::Prefer { attribute, choice } => {
            if !valid_choice(&attribute, &choice) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            sqlx::query("INSERT INTO manager_preferences(owner,attribute,choice) VALUES($1,$2,$3) ON CONFLICT(owner,attribute) DO UPDATE SET choice=excluded.choice").bind(&u.name).bind(attribute).bind(choice).execute(&mut *tx).await?;
            serde_json::json!(true)
        }
        Desk::Read { group } => {
            let start = group.start();
            let rows = sqlx::query_scalar::<_, String>(
                "SELECT data FROM manager_tabs WHERE owner=$1 AND position>=$2 AND position<$3 ORDER BY position",
            )
            .bind(&u.name).bind(start).bind(start+16)
            .fetch_all(&mut *tx)
            .await?;
            serde_json::json!(
                rows.iter()
                    .filter_map(|s| serde_json::from_str::<Target>(s).ok())
                    .filter(|t| t.accessible(&site, &u))
                    .collect::<Vec<_>>()
            )
        }
        Desk::Save { tabs, group } => {
            let start = group.start();
            if start == 32 && !tabs.is_empty() {
                let active = sqlx::query_scalar::<_, String>(
                    "SELECT choice FROM manager_preferences WHERE owner=$1 AND attribute='recent'",
                )
                .bind(&u.name)
                .fetch_optional(&mut *tx)
                .await?;
                if active.as_deref() != Some("on") {
                    return Ok(Code::FORBIDDEN.into_response());
                }
            }
            if start != 16 && tabs.iter().any(|t| matches!(t, Target::Tools(_))) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            if tabs.len() > 16 || !tabs.iter().all(|t| t.accessible(&site, &u)) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            sqlx::query("DELETE FROM manager_tabs WHERE owner=$1 AND position>=$2 AND position<$3")
                .bind(&u.name)
                .bind(start)
                .bind(start + 16)
                .execute(&mut *tx)
                .await?;
            for (position, tab) in tabs.iter().enumerate() {
                let page = if let Target::Pages(id) = tab { *id } else { 0 };
                sqlx::query(
                    "INSERT INTO manager_tabs(owner,position,page,data) VALUES($1,$2,$3,$4)",
                )
                .bind(&u.name)
                .bind(start + position as i64)
                .bind(i64::from(page))
                .bind(serde_json::to_string(tab).unwrap())
                .execute(&mut *tx)
                .await?;
            }
            serde_json::json!(true)
        }
    };
    tx.commit().await?;
    Ok(([("cache-control", "no-store")], Json(data)).into_response())
}
pub async fn desk(s: Session, Json(cmd): Json<Desk>) -> Response {
    personal(s, cmd)
        .await
        .unwrap_or_else(|_| Code::INTERNAL_SERVER_ERROR.into_response())
}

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
    let Some(u) = crate::user(&s)
        .await
        .filter(|u| u.editor() && u.allows("team"))
    else {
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
