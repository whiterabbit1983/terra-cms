//! The registry can invalidate one login without touching the other identity
//! in the same browser. Its public handles alone never authorize a request.
use crate::{audit, db, site::now, store::digest, user};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{AnyConnection, AnyPool, Result, query, query_as, query_scalar};

pub const MANAGER: &str = "manager";
pub const VISITOR: &str = "visitor";
pub(crate) const TTL: i64 = 12 * 3600;

pub async fn init(pool: &AnyPool) -> Result<()> {
    query("CREATE TABLE IF NOT EXISTS active_logins(id TEXT PRIMARY KEY,kind TEXT NOT NULL,account TEXT NOT NULL,started BIGINT NOT NULL,seen BIGINT NOT NULL)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS login_expiry ON active_logins(started)")
        .execute(pool)
        .await?;
    Ok(())
}

pub(crate) fn handle(s: &Session, kind: &str) -> Option<String> {
    s.get::<String>(&format!("{kind}_nonce"))
        .map(|v| digest(&v))
}

pub async fn trim(conn: &mut AnyConnection, name: &str, keep: u8) -> Result<()> {
    query("DELETE FROM active_logins WHERE kind='manager' AND account=$1 AND id NOT IN (SELECT id FROM active_logins WHERE kind='manager' AND account=$1 ORDER BY started DESC,id DESC LIMIT $2)").bind(name).bind(i64::from(keep)).execute(conn).await?;
    Ok(())
}
pub async fn start(s: &Session, kind: &str, name: &str, hash: String) -> Result<()> {
    let nonce = format!(
        "{:032x}{:032x}",
        rand::random::<u128>(),
        rand::random::<u128>()
    );
    let time = now() as i64;
    let mut tx = db().0.begin().await?;
    query("DELETE FROM active_logins WHERE started<=$1 OR id=$2")
        .bind(time - TTL)
        .bind(handle(s, kind).unwrap_or_default())
        .execute(&mut *tx)
        .await?;
    if kind == MANAGER {
        let limit = crate::staff::access::limit(&mut tx, name).await?;
        if limit > 0 {
            trim(&mut tx, name, limit - 1).await?
        }
    }
    query("INSERT INTO active_logins(id,kind,account,started,seen) VALUES($1,$2,$3,$4,$4)")
        .bind(digest(&nonce))
        .bind(kind)
        .bind(name)
        .bind(time)
        .execute(&mut *tx)
        .await?;
    if kind == MANAGER {
        audit::record(&mut tx, name, "manager.login", "admin", 0).await?
    }
    tx.commit().await?;
    s.put(&format!("{kind}_nonce"), nonce);
    s.put(&format!("{kind}_credential"), hash);
    Ok(())
}

pub async fn credential(s: &Session, kind: &str) -> Result<Option<String>> {
    let Some(id) = handle(s, kind) else {
        return Ok(None);
    };
    let time = now() as i64;
    let Some(seen) = query_scalar::<_, i64>(
        "SELECT seen FROM active_logins WHERE id=$1 AND kind=$2 AND started>$3",
    )
    .bind(&id)
    .bind(kind)
    .bind(time - TTL)
    .fetch_optional(&db().0)
    .await?
    else {
        return Ok(None);
    };
    if time - seen >= 60 {
        query("UPDATE active_logins SET seen=$1 WHERE id=$2 AND seen<$1")
            .bind(time)
            .bind(id)
            .execute(&db().0)
            .await?;
    }
    Ok(s.get::<String>(&format!("{kind}_credential")))
}

pub async fn end(s: &Session, kind: &str) -> Result<()> {
    let id = handle(s, kind);
    s.forget(&format!("{kind}_nonce"));
    s.forget(&format!("{kind}_credential"));
    if let Some(id) = id {
        query("DELETE FROM active_logins WHERE id=$1")
            .bind(id)
            .execute(&db().0)
            .await?;
    }
    Ok(())
}

pub async fn clear(conn: &mut AnyConnection, kind: &str, name: &str) -> Result<()> {
    query("DELETE FROM active_logins WHERE kind=$1 AND account=$2")
        .bind(kind)
        .bind(name)
        .execute(conn)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Command {
    List,
    Revoke { id: String },
}

async fn execute(s: &Session, actor: &str, cmd: Command) -> Result<Value> {
    let current = handle(s, MANAGER).unwrap_or_default();
    match cmd {
        Command::List => {
            let rows=query_as::<_,(String,String,String,i64,i64)>("SELECT id,kind,account,started,seen FROM active_logins WHERE started>$1 ORDER BY seen DESC,id")
                .bind(now() as i64-TTL).fetch_all(&db().0).await?;
            Ok(Value::Array(rows.into_iter().map(|(id,kind,name,started,seen)|json!({"id":id,"kind":kind,"name":name,"started":started,"seen":seen,"current":id==current})).collect()))
        }
        Command::Revoke { id } => {
            let mut tx = db().0.begin().await?;
            let (kind, name) = query_as::<_, (String, String)>(
                "DELETE FROM active_logins WHERE id=$1 AND id<>$2 RETURNING kind,account",
            )
            .bind(id)
            .bind(current)
            .fetch_one(&mut *tx)
            .await?;
            audit::record(
                &mut tx,
                actor,
                "manager.disconnect",
                &format!("{kind} · {name}"),
                0,
            )
            .await?;
            tx.commit().await?;
            Ok(json!(true))
        }
    }
}

pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    match execute(&s, &u.name, cmd).await {
        Ok(v) => ([("cache-control", "no-store")], Json(v)).into_response(),
        Err(sqlx::Error::RowNotFound) => (
            StatusCode::CONFLICT,
            "Эта сессия уже завершена или является текущей",
        )
            .into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
