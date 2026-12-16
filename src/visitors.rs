use crate::{db, render::escape, site::customize::valid_groups, store::digest, user};
use axum::{
    Json,
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use laravel::prelude::{Router, Session};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{query, query_as};

use crate::sessions::{self, VISITOR};

mod profile;
pub use profile::Community;
pub struct Visitor {
    pub(crate) name: String,
    pub groups: Vec<String>,
}

async fn lookup(hash: &str) -> sqlx::Result<Option<Visitor>> {
    let row =
        query_as::<_, (String, String)>("SELECT name,memberships FROM visitors WHERE token=$1")
            .bind(hash)
            .fetch_optional(&db().0)
            .await?;
    row.map(|(name, raw)| {
        let groups = serde_json::from_str(&raw).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
        Ok(Visitor { name, groups })
    })
    .transpose()
}

pub async fn current(s: &Session) -> sqlx::Result<Option<Visitor>> {
    match sessions::credential(s, VISITOR).await? {
        Some(token) => lookup(&token).await,
        None => Ok(None),
    }
}

pub fn screen(
    s: &Session,
    visitor: Option<&Visitor>,
    status: StatusCode,
    register: bool,
) -> Response {
    let heading = match status {
        StatusCode::UNAUTHORIZED => "Войдите для просмотра страницы",
        StatusCode::FORBIDDEN => "Нет доступа к этому разделу",
        _ if visitor.is_some() => "Личный кабинет",
        _ => "Вход на сайт",
    };
    let body = if let Some(v) = visitor {
        format!(
            "<p>Вы вошли как <strong>{}</strong></p><button>Выйти</button><details><summary>Сменить пароль</summary><label>Текущий пароль<input id=current type=password autocomplete=current-password></label><button type=button id=rotate>Получить новый пароль и завершить все входы</button></details>",
            escape(&v.name)
        )
    } else {
        "<label>Имя<input name=name required autocomplete=username autofocus></label><label>Пароль<input name=password type=password required autocomplete=current-password></label><label>Код, если включена двойная проверка<input name=code autocomplete=one-time-code></label><button>Войти</button>".into()
    };
    let html = include_str!("../resources/views/account.html").replace("__STYLE__",include_str!("../resources/css/account.css"))
        .replace("__PROFILE__",if visitor.is_some(){include_str!("../resources/js/public/profile.js")}else{""})
        .replace("__TOKEN__", &s.token())
        .replace(
            "__ACTION__",
            if visitor.is_some() { "logout" } else { "login" },
        )
        .replace("__REGISTER__",if register {r#"<details><summary>Подать заявку на регистрацию</summary><form id="signup"><label>Имя: от трёх букв или цифр, допускаются - и _<input name="name" required minlength="3" maxlength="96" autocomplete="off"></label>__CUSTOM__<button>Подать заявку</button><p role="alert"></p></form></details>"#}else{""})
        .replace("__CUSTOM__",&crate::site().community.controls())
        .replace("__MAIL__",if !crate::recovery::configured(){""}else if visitor.is_some(){r#"<p><a href="/account/recovery?bind">Подтвердить почту</a></p>"#}else{r#"<p><a href="/account/recovery">Забыли пароль?</a></p>"#})
        .replace("__MFA__",if visitor.is_some()&&crate::mfa::enabled(){r#"<p><a href="/account/mfa">Двойная проверка</a></p>"#}else{""})
        .replace("__HEADING__", heading)
        .replace("__BODY__", &body);
    (
        status,
        [
            ("cache-control", "private, no-store"),
            ("x-frame-options", "DENY"),
        ],
        Html(html),
    )
        .into_response()
}

async fn account(s: Session) -> Response {
    match current(&s).await {
        Ok(v) => screen(
            &s,
            v.as_ref(),
            StatusCode::OK,
            v.is_none() && crate::registration::enabled().await.unwrap_or(false),
        ),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

#[derive(Deserialize)]
struct Credentials {
    name: String,
    #[serde(default)]
    code: String,
    password: String,
}

fn completed(login: bool) -> Response {
    let mut res = StatusCode::NO_CONTENT.into_response();
    if let Some(path) = crate::site().account_path(login)
        && let Ok(value) = path.parse()
    {
        res.headers_mut().insert("x-terra-next", value);
    }
    res
}
async fn login(s: Session, Json(credentials): Json<Credentials>) -> laravel::Result<Response> {
    let hash = digest(&credentials.password);
    let Ok(result) = lookup(&hash).await else {
        return Ok(StatusCode::SERVICE_UNAVAILABLE.into_response());
    };
    if !result.is_some_and(|v| v.name == credentials.name.trim()) {
        tokio::time::sleep(std::time::Duration::from_millis(650)).await;
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    }
    let _guard = crate::recovery::LOCK.lock().await;
    if lookup(&hash).await.ok().flatten().is_none()
        || !crate::mfa::login(VISITOR, credentials.name.trim(), &credentials.code).await
    {
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    }
    s.regenerate()?;
    if sessions::start(&s, VISITOR, credentials.name.trim(), hash)
        .await
        .is_err()
    {
        return Ok(StatusCode::SERVICE_UNAVAILABLE.into_response());
    }
    Ok(completed(true))
}

async fn logout(s: Session) -> laravel::Result<Response> {
    if sessions::end(&s, VISITOR).await.is_err() {
        eprintln!("Session registry unavailable")
    }
    s.regenerate()?;
    Ok(completed(false))
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Command {
    List,
    Create { name: String, groups: Vec<String> },
    Assign { name: String, groups: Vec<String> },
    Revoke { name: String },
}

async fn execute(cmd: Command, actor: &str) -> sqlx::Result<Value> {
    let _guard = crate::recovery::LOCK.lock().await;
    let mut tx = db().0.begin().await?;
    let (action, target) = match &cmd {
        Command::List => ("", "".to_owned()),
        Command::Create { name, groups } => {
            ("visitor.create", format!("{name} · {}", groups.join(", ")))
        }
        Command::Assign { name, groups } => {
            ("visitor.groups", format!("{name} · {}", groups.join(", ")))
        }
        Command::Revoke { name } => ("visitor.revoke", name.clone()),
    };
    let pool = &mut *tx;
    let result: sqlx::Result<Value> = match cmd {
        Command::List => {
            let rows = query_as::<_, (String, String)>(
                "SELECT name,memberships FROM visitors ORDER BY name",
            )
            .fetch_all(pool)
            .await?;
            let mut list = Vec::new();
            for (name, raw) in rows {
                let groups: Vec<String> =
                    serde_json::from_str(&raw).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
                list.push(json!({"name":name,"groups":groups}));
            }
            Ok(json!(list))
        }
        Command::Create { name, groups } => {
            let key = format!("{:032x}", rand::random::<u128>());
            query("INSERT INTO visitors(name,memberships,token) VALUES($1,$2,$3)")
                .bind(name)
                .bind(json!(groups).to_string())
                .bind(digest(&key))
                .execute(pool)
                .await?;
            Ok(json!({"key":key}))
        }
        Command::Assign { name, groups } => {
            let result = query("UPDATE visitors SET memberships=$1 WHERE name=$2")
                .bind(json!(groups).to_string())
                .bind(name)
                .execute(pool)
                .await?;
            Ok(json!(result.rows_affected()))
        }
        Command::Revoke { name } => {
            crate::mfa::remove(pool, VISITOR, &name).await?;
            crate::recovery::invalidate(pool, VISITOR, &name, true).await?;
            sessions::clear(pool, VISITOR, &name).await?;
            query("DELETE FROM visitor_profile WHERE owner=$1")
                .bind(&name)
                .execute(&mut *pool)
                .await?;
            let result = query("DELETE FROM visitors WHERE name=$1")
                .bind(name)
                .execute(pool)
                .await?;
            Ok(json!(result.rows_affected()))
        }
    };
    let value = result?;
    if !action.is_empty() && value != json!(0) {
        crate::audit::record(&mut tx, actor, action, &target, 0).await?;
    }
    tx.commit().await?;
    Ok(value)
}

async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if let Command::Create { name, groups } | Command::Assign { name, groups } = &cmd
        && (name.is_empty()
            || name.trim() != name
            || name.len() > 96
            || name.chars().any(char::is_control)
            || !valid_groups(groups, false))
    {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            "Проверьте имя и названия групп.",
        )
            .into_response();
    }
    match execute(cmd, &u.name).await {
        Ok(v) => ([("cache-control", "no-store")], Json(v)).into_response(),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            (StatusCode::CONFLICT, "Имя уже занято").into_response()
        }
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

pub fn routes(r: &mut Router) {
    r.get("/account", account);
    r.post("/account/profile", profile::manage);
    r.post("/account/sessions", profile::sessions);
    r.post("/account/login", login);
    r.post("/account/logout", logout);
    r.post("/admin/visitors", manage);
}
