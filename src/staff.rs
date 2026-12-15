//! Manager profiles are deliberately separate from credentials and visitor records.
pub(crate) mod access;
use crate::{audit, db, user};
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{query, query_scalar};

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    first: String,
    last: String,
    title: String,
    avatar: Option<i64>,
    display: String,
    department: String,
    bio: String,
}
impl Profile {
    fn valid(&self) -> bool {
        [&self.first, &self.last, &self.title]
            .iter()
            .all(|v| v.len() <= 128 && !v.chars().any(char::is_control))
            && self.display.len() <= 128
            && self.department.len() <= 128
            && self.bio.len() <= 2000
            && [&self.display, &self.department, &self.bio]
                .iter()
                .all(|v| !v.contains('\0'))
    }
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Activity,
    History {
        before: Option<i64>,
    },
    Inspect {
        role: String,
        page: u32,
    },
    Directory {
        command: access::Change,
    },
    Read {
        owner: Option<String>,
    },
    Save {
        owner: Option<String>,
        token: String,
        profile: Profile,
    },
}
fn reply(value: Value) -> Response {
    ([("cache-control", "no-store")], Json(value)).into_response()
}
async fn execute(s: Session, cmd: Command) -> sqlx::Result<Response> {
    let _guard = crate::SAVE.lock().await;
    let _accounts = crate::recovery::LOCK.lock().await;
    let Some(u) = user(&s).await else {
        return Ok(Code::UNAUTHORIZED.into_response());
    };
    let owner = match &cmd {
        Command::Activity => {
            if !u.admin() {
                return Ok(Code::FORBIDDEN.into_response());
            }
            return Ok(reply(crate::site::editorial::activity().await?));
        }
        Command::History { before } => {
            if !u.admin() {
                return Ok(Code::FORBIDDEN.into_response());
            }
            let events=sqlx::query_as::<_,(i64,i64,String,String,String)>("SELECT id,ts,actor,action,target FROM admin_audit WHERE id<$1 AND action LIKE 'staff.%' ORDER BY id DESC LIMIT 50").bind(before.unwrap_or(i64::MAX)).fetch_all(&db().0).await?;
            return Ok(reply(json!(events)));
        }
        Command::Inspect { role, page } => {
            if !u.admin() {
                return Ok(Code::FORBIDDEN.into_response());
            }
            let site = crate::site();
            if !matches!(role.as_str(), "admin" | "viewer" | "editor") && !site.has_role(role) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            return Ok(site
                .inspect_role(role, *page)
                .map(reply)
                .unwrap_or_else(|| Code::NOT_FOUND.into_response()));
        }
        Command::Directory { command } => {
            if !u.admin() {
                return Ok(Code::FORBIDDEN.into_response());
            }
            return access::run(&u.name, command).await;
        }
        Command::Read { owner } | Command::Save { owner, .. } => {
            owner.as_deref().unwrap_or(&u.name)
        }
    };
    if owner != u.name && !u.admin() {
        return Ok(Code::FORBIDDEN.into_response());
    }
    let mut tx = db().0.begin().await?;
    if owner != "root"
        && query_scalar::<_, String>("SELECT name FROM accounts WHERE name=$1")
            .bind(owner)
            .fetch_optional(&mut *tx)
            .await?
            .is_none()
    {
        return Ok(Code::NOT_FOUND.into_response());
    }
    let (current, data) = sqlx::query_as::<_, (String, String)>(
        "SELECT token,data FROM staff_profiles WHERE owner=$1",
    )
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await?
    .unwrap_or_else(|| (String::new(), "{}".into()));
    if let Command::Save {
        ref token,
        ref profile,
        ..
    } = cmd
    {
        if *token != current {
            return Ok(Code::CONFLICT.into_response());
        }
        if let Some(id) = profile.avatar
            && query_scalar::<_, i64>("SELECT id FROM media WHERE id=$1")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?
                .is_none()
        {
            return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
        }
        if !profile.valid() {
            return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
        }
        let token = format!("{:032x}", rand::random::<u128>());
        query("INSERT INTO staff_profiles(owner,token,data) VALUES($1,$2,$3) ON CONFLICT(owner) DO UPDATE SET token=excluded.token,data=excluded.data").bind(owner).bind(&token).bind(serde_json::to_string(profile).unwrap()).execute(&mut *tx).await?;
        audit::record(&mut tx, &u.name, "manager.profile", owner, 0).await?;
        tx.commit().await?;
        return Ok(reply(json!({"token":token})));
    }
    let Ok(profile) = serde_json::from_str::<Profile>(&data) else {
        return Ok(Code::INTERNAL_SERVER_ERROR.into_response());
    };
    Ok(reply(
        json!({"owner":owner,"token":current,"profile":profile}),
    ))
}
pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    execute(s, cmd)
        .await
        .unwrap_or_else(|_| Code::INTERNAL_SERVER_ERROR.into_response())
}
