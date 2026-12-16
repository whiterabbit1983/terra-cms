//! Public submissions stay outside the visitor table until explicitly approved.
use crate::{
    audit, db,
    site::{customize::valid_groups, now},
    store::digest,
    user,
};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::{Router, Session};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{AnyPool, Result, query, query_as, query_scalar};

pub async fn init(pool: &AnyPool) -> Result<()> {
    for stmt in [
        "CREATE TABLE IF NOT EXISTS registration(id BIGINT PRIMARY KEY,enabled BIGINT NOT NULL,last_request BIGINT NOT NULL)",
        "INSERT INTO registration VALUES(1,0,0) ON CONFLICT(id) DO NOTHING",
        "CREATE TABLE IF NOT EXISTS applicants(id TEXT PRIMARY KEY,name TEXT NOT NULL UNIQUE,token TEXT NOT NULL,created BIGINT NOT NULL)",
    ] {
        query(stmt).execute(pool).await?;
    }
    Ok(())
}

pub async fn enabled() -> Result<bool> {
    Ok(
        query_scalar::<_, i64>("SELECT enabled FROM registration WHERE id=1")
            .fetch_one(&db().0)
            .await?
            == 1,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Application {
    name: String,
    #[serde(default)]
    fields: std::collections::BTreeMap<String, String>,
}

async fn apply(name: &str, profile: String) -> Result<Response> {
    let mut tx = db().0.begin().await?;
    let time = now() as i64;
    // Serialize admission across requests, including the queue size check.
    let allowed = query(
        "UPDATE registration SET last_request=$1 WHERE id=1 AND enabled=1 AND last_request<=$2",
    )
    .bind(time)
    .bind(time - 5)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if allowed == 0 {
        let on = query_scalar::<_, i64>("SELECT enabled FROM registration WHERE id=1")
            .fetch_one(&mut *tx)
            .await?;
        return Ok(if on == 0 {
            StatusCode::FORBIDDEN
        } else {
            StatusCode::TOO_MANY_REQUESTS
        }
        .into_response());
    }
    let id = format!("{:032x}", rand::random::<u128>());
    let key = format!(
        "{:032x}{:032x}",
        rand::random::<u128>(),
        rand::random::<u128>()
    );
    let n = query(
        "INSERT INTO applicants(id,name,token,created)
        SELECT $1,$2,$3,$4 WHERE NOT EXISTS(SELECT 1 FROM visitors WHERE name=$2)
        AND (SELECT COUNT(*) FROM applicants)<100 ON CONFLICT(name) DO NOTHING",
    )
    .bind(&id)
    .bind(name)
    .bind(digest(&key))
    .bind(time)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let automatic = query_scalar::<_, i64>("SELECT COUNT(*) FROM signup_mode WHERE id=1")
        .fetch_one(&mut *tx)
        .await?
        == 1;
    if n == 1 && automatic {
        query("INSERT INTO visitors(name,memberships,token) SELECT name,'[]',token FROM applicants WHERE id=$1").bind(&id).execute(&mut *tx).await?;
        query("DELETE FROM applicants WHERE id=$1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        query("INSERT INTO visitor_profile(owner,token,data) VALUES($1,$2,$3)")
            .bind(name)
            .bind(format!("{:032x}", rand::random::<u128>()))
            .bind(&profile)
            .execute(&mut *tx)
            .await?;
        audit::record(&mut tx, "system.signup", "visitor.automatic", name, 0).await?;
    } else if n == 1 {
        query("INSERT INTO signup_data(id,data) VALUES($1,$2)")
            .bind(&id)
            .bind(&profile)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    if n == 0 {
        return Ok(StatusCode::CONFLICT.into_response());
    }
    Ok((
        StatusCode::CREATED,
        [("cache-control", "private, no-store")],
        Json(json!({"key":key,"automatic":automatic})),
    )
        .into_response())
}

async fn submit(Json(input): Json<Application>) -> Response {
    let name = input.name.trim();
    if name.len() > 96
        || name.chars().count() < 3
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Some(profile) = crate::site().community.registration(input.fields) else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    apply(name, profile)
        .await
        .unwrap_or_else(|_| StatusCode::SERVICE_UNAVAILABLE.into_response())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Command {
    List,
    Configure { enabled: bool },
    Mode { automatic: bool },
    Approve { id: String, groups: Vec<String> },
    Reject { id: String },
}

async fn execute(actor: &str, cmd: Command) -> Result<Value> {
    if matches!(cmd, Command::List) {
        let rows = query_as::<_, (String, String, i64)>(
            "SELECT id,name,created FROM applicants ORDER BY created,id",
        )
        .fetch_all(&db().0)
        .await?;
        let items: Vec<_> = rows
            .into_iter()
            .map(|(id, name, created)| json!({"id":id,"name":name,"created":created}))
            .collect();
        let automatic = query_scalar::<_, i64>("SELECT COUNT(*) FROM signup_mode WHERE id=1")
            .fetch_one(&db().0)
            .await?
            == 1;
        return Ok(json!({"enabled":enabled().await?,"items":items,"automatic":automatic}));
    }
    let _guard = crate::recovery::LOCK.lock().await;
    let mut tx = db().0.begin().await?;
    let (action, target) = match cmd {
        Command::List => unreachable!(),
        Command::Mode { automatic } => {
            query(if automatic {
                "INSERT INTO signup_mode VALUES(1) ON CONFLICT(id) DO NOTHING"
            } else {
                "DELETE FROM signup_mode WHERE id=1"
            })
            .execute(&mut *tx)
            .await?;
            ("visitor.signup_mode", automatic.to_string())
        }
        Command::Configure { enabled } => {
            query("UPDATE registration SET enabled=$1 WHERE id=1")
                .bind(i64::from(enabled))
                .execute(&mut *tx)
                .await?;
            ("visitor.registration", enabled.to_string())
        }
        Command::Approve { id, groups } => {
            let profile =
                query_scalar::<_, String>("DELETE FROM signup_data WHERE id=$1 RETURNING data")
                    .bind(&id)
                    .fetch_optional(&mut *tx)
                    .await?;
            let (name, token) = query_as::<_, (String, String)>(
                "DELETE FROM applicants WHERE id=$1 RETURNING name,token",
            )
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
            query("INSERT INTO visitors(name,memberships,token) VALUES($1,$2,$3)")
                .bind(&name)
                .bind(json!(groups).to_string())
                .bind(token)
                .execute(&mut *tx)
                .await?;
            if let Some(raw) = profile {
                query("INSERT INTO visitor_profile(owner,token,data) VALUES($1,$2,$3)")
                    .bind(&name)
                    .bind(format!("{:032x}", rand::random::<u128>()))
                    .bind(raw)
                    .execute(&mut *tx)
                    .await?;
            }
            ("visitor.approve", format!("{name} · {}", groups.join(", ")))
        }
        Command::Reject { id } => {
            query("DELETE FROM signup_data WHERE id=$1")
                .bind(&id)
                .execute(&mut *tx)
                .await?;
            let name =
                query_scalar::<_, String>("DELETE FROM applicants WHERE id=$1 RETURNING name")
                    .bind(id)
                    .fetch_one(&mut *tx)
                    .await?;
            ("visitor.reject", name)
        }
    };
    audit::record(&mut tx, actor, action, &target, 0).await?;
    tx.commit().await?;
    Ok(json!(true))
}

async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if let Command::Approve { groups, .. } = &cmd
        && !valid_groups(groups, false)
    {
        return (StatusCode::BAD_REQUEST, "Проверьте группы").into_response();
    }
    match execute(&u.name, cmd).await {
        Ok(v) => ([("cache-control", "no-store")], Json(v)).into_response(),
        Err(sqlx::Error::RowNotFound | sqlx::Error::Database(_)) => {
            (StatusCode::CONFLICT, "Заявка обработана или имя занято").into_response()
        }
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
pub fn routes(r: &mut Router) {
    r.post("/account/register", submit);
    r.post("/admin/registration", manage);
}
