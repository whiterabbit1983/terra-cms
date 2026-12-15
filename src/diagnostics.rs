//! Log only fixed diagnostic messages. Never include a URL, request, exception or user input.
use crate::{audit, db, site::now, store::digest, user};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{AnyPool, Result, query, query_as};

pub async fn init(pool: &AnyPool) -> Result<()> {
    query("CREATE TABLE IF NOT EXISTS diagnostics(
        id TEXT PRIMARY KEY, area TEXT NOT NULL, page BIGINT NOT NULL, revision BIGINT NOT NULL,
        message TEXT NOT NULL, first_seen BIGINT NOT NULL, last_seen BIGINT NOT NULL, hits BIGINT NOT NULL)")
        .execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS diagnostics_time ON diagnostics(last_seen,id)")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn report(area: &'static str, page: u32, revision: u64, message: &'static str) {
    if record(area, page, revision, message).await.is_err() {
        eprintln!("Terra {area} #{page} revision {revision}: {message}");
    }
}

async fn record(area: &str, page: u32, revision: u64, message: &str) -> Result<()> {
    let id = digest(&format!("{area}:{page}:{revision}:{message}"));
    let mut tx = db().0.begin().await?;
    let hits:i64=sqlx::query_scalar("INSERT INTO diagnostics(id,area,page,revision,message,first_seen,last_seen,hits)
        VALUES($1,$2,$3,$4,$5,$6,$6,1) ON CONFLICT(id) DO UPDATE SET last_seen=excluded.last_seen,hits=diagnostics.hits+1 RETURNING hits")
        .bind(id).bind(area).bind(i64::from(page)).bind(revision as i64).bind(message).bind(now() as i64)
        .fetch_one(&mut *tx).await?;
    if hits == 1 {
        query("DELETE FROM diagnostics WHERE id NOT IN (SELECT id FROM diagnostics ORDER BY last_seen DESC,id LIMIT 500)").execute(&mut *tx).await?;
    }
    tx.commit().await
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Command {
    List,
    Resolve { id: String, hits: i64 },
}
type Entry = (String, String, i64, i64, String, i64, i64, i64);

async fn execute(actor: &str, cmd: Command) -> Result<Value> {
    match cmd {
        Command::List => {
            let rows:Vec<Entry>=query_as("SELECT id,area,page,revision,message,first_seen,last_seen,hits FROM diagnostics ORDER BY last_seen DESC,id LIMIT 500").fetch_all(&db().0).await?;
            Ok(Value::Array(rows.into_iter().map(|(id,area,page,revision,message,first,last,hits)|
                json!({"id":id,"area":area,"page":page,"revision":revision,"message":message,"first":first,"last":last,"hits":hits})).collect()))
        }
        Command::Resolve { id, hits } => {
            let mut tx = db().0.begin().await?;
            let (area, page) = query_as::<_, (String, i64)>(
                "DELETE FROM diagnostics WHERE id=$1 AND hits=$2 RETURNING area,page",
            )
            .bind(id)
            .bind(hits)
            .fetch_one(&mut *tx)
            .await?;
            audit::record(
                &mut tx,
                actor,
                "system.resolve",
                &format!("{area} #{page}"),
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
    match execute(&u.name, cmd).await {
        Ok(v) => ([("cache-control", "no-store")], Json(v)).into_response(),
        Err(sqlx::Error::RowNotFound) => (
            StatusCode::CONFLICT,
            "Ошибка уже закрыта или повторилась. Обновите список.",
        )
            .into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
