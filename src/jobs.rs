//! A single durable worker for idempotent, allow-listed maintenance only.
use crate::{audit, db, diagnostics, site, user};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{AnyPool, Result, query, query_as, query_scalar};
use std::time::Duration;

pub async fn init(pool: &AnyPool) -> Result<()> {
    query("CREATE TABLE IF NOT EXISTS maintenance_jobs(
        id TEXT PRIMARY KEY,kind TEXT NOT NULL,due BIGINT NOT NULL,period BIGINT NOT NULL,
        state TEXT NOT NULL,updated BIGINT NOT NULL,attempts BIGINT NOT NULL,message TEXT NOT NULL)")
        .execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS jobs_due ON maintenance_jobs(state,due)")
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    List,
    Schedule { kind: String, due: i64, period: i64 },
    Cancel { id: String },
    Retry { id: String },
}

type Job = (String, String, i64, i64, String, i64, i64, String);

async fn execute(actor: &str, cmd: Command) -> Result<Value> {
    let now = site::now() as i64;
    let mut tx = db().0.begin().await?;
    let (op, id) = match cmd {
        Command::List => {
            let jobs:Vec<Job>=query_as("SELECT id,kind,due,period,state,updated,attempts,message FROM maintenance_jobs ORDER BY updated DESC,id").fetch_all(&mut *tx).await?;
            return Ok(Value::Array(jobs.into_iter().map(|(id,kind,due,period,state,updated,attempts,message)|
                json!({"id":id,"kind":kind,"due":due,"period":period,"state":state,"updated":updated,"attempts":attempts,"message":message})).collect()));
        }
        Command::Schedule { kind, due, period } => {
            if !matches!(kind.as_str(), "clear" | "prune" | "bindings")
                || !(0..=now + 366 * 86400).contains(&due)
                || !matches!(period, 0 | 3600 | 86400 | 604800)
            {
                return Err(sqlx::Error::Protocol("invalid schedule".into()));
            }
            let id = format!("{:032x}", rand::random::<u128>());
            let count:i64=query_scalar("SELECT COUNT(*) FROM maintenance_jobs WHERE state IN ('queued','running','failed')").fetch_one(&mut *tx).await?;
            if count >= 100 {
                return Err(sqlx::Error::Protocol("job limit".into()));
            }
            query("DELETE FROM maintenance_jobs WHERE state IN ('done','cancelled') AND id NOT IN (SELECT id FROM maintenance_jobs WHERE state IN ('done','cancelled') ORDER BY updated DESC LIMIT 100)").execute(&mut *tx).await?;
            query("INSERT INTO maintenance_jobs(id,kind,due,period,state,updated,attempts,message) VALUES($1,$2,$3,$4,'queued',$5,0,'')")
                .bind(&id).bind(kind).bind(due.max(now)).bind(period).bind(now).execute(&mut *tx).await?;
            ("system.schedule", id)
        }
        Command::Cancel { id } => {
            if query("UPDATE maintenance_jobs SET state='cancelled',updated=$1 WHERE id=$2 AND state IN ('queued','failed')").bind(now).bind(&id).execute(&mut *tx).await?.rows_affected()==0{return Err(sqlx::Error::RowNotFound)}
            ("system.cancel", id)
        }
        Command::Retry { id } => {
            if query("UPDATE maintenance_jobs SET state='queued',due=$1,updated=$1,attempts=0 WHERE id=$2 AND state='failed'").bind(now).bind(&id).execute(&mut *tx).await?.rows_affected()==0{return Err(sqlx::Error::RowNotFound)}
            ("system.retry", id)
        }
    };
    audit::record(&mut tx, actor, op, &id, 0).await?;
    tx.commit().await?;
    Ok(json!({"id":id}))
}

pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    match execute(&u.name, cmd).await {
        Ok(v) => ([("cache-control", "no-store")], Json(v)).into_response(),
        Err(sqlx::Error::Protocol(_)) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "Проверьте расписание и лимит очереди",
        )
            .into_response(),
        Err(sqlx::Error::RowNotFound) => {
            (StatusCode::CONFLICT, "Задача уже выполняется или завершена").into_response()
        }
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn prune() -> Result<String> {
    let mut tx = db().0.begin().await?;
    let now = site::now() as i64;
    let sessions = query("DELETE FROM active_logins WHERE started<=$1")
        .bind(now - crate::sessions::TTL)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    query("DELETE FROM mail_codes WHERE issued<=$1")
        .bind(now - 900)
        .execute(&mut *tx)
        .await?;
    let drafts = query("DELETE FROM autosaves WHERE updated<=$1")
        .bind(now - crate::drafts::TTL)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    let entries = crate::webforms::expire(&mut tx, now).await?;
    if let Some(days) = std::env::var_os("TERRA_APPLICANT_DAYS") {
        let days = days
            .to_str()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|n| (1..=36500).contains(n))
            .ok_or_else(|| sqlx::Error::Protocol("Invalid TERRA_APPLICANT_DAYS".into()))?;
        let ids =
            query_scalar::<_, String>("DELETE FROM applicants WHERE created<=$1 RETURNING id")
                .bind(now - days * 86400)
                .fetch_all(&mut *tx)
                .await?;
        for id in &ids {
            query("DELETE FROM signup_data WHERE id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        if !ids.is_empty() {
            audit::record(
                &mut tx,
                "system",
                "registration.expire",
                &ids.len().to_string(),
                0,
            )
            .await?;
        }
    }
    let events = if let Some(value) = std::env::var_os("TERRA_AUDIT_DAYS") {
        audit::expire(&mut tx, value.to_string_lossy().parse().unwrap_or_default()).await?
    } else {
        0
    };
    tx.commit().await?;
    Ok(format!(
        "Удалено сессий: {sessions}, автокопий: {drafts}, событий: {events}, заявок: {entries}"
    ))
}

async fn tick() -> Result<bool> {
    let now = site::now() as i64;
    let pool = &db().0;
    let next=query_as::<_,(String,String,i64,i64,i64)>("SELECT id,kind,due,period,attempts FROM maintenance_jobs WHERE (state='queued' AND due<=$1) OR (state='running' AND updated<=$2) ORDER BY due,id LIMIT 1")
        .bind(now).bind(now-300).fetch_optional(pool).await?;
    let Some((id, kind, due, period, attempts)) = next else {
        return Ok(false);
    };
    let claimed=query("UPDATE maintenance_jobs SET state='running',updated=$1,attempts=attempts+1 WHERE id=$2 AND ((state='queued' AND due<=$1) OR (state='running' AND updated<=$3))")
        .bind(now).bind(&id).bind(now-300).execute(pool).await?.rows_affected();
    if claimed == 0 {
        return Ok(false);
    }
    let result = match kind.as_str() {
        "clear" => crate::replica::clear()
            .await
            .map(|_| "Кеш очищен".to_string())
            .map_err(|_| "Ошибка сброса кеша"),
        "prune" => prune().await.map_err(|_| "Ошибка очистки хранилища"),
        "bindings" => site()
            .bindings(None)
            .await
            .map(|b| format!("Проверено файлов: {}", b.len())),
        _ => Err("Неизвестная задача"),
    };
    let finished = site::now() as i64;
    let (state, next, tries, message) = match result {
        Ok(msg) if period > 0 => (
            "queued",
            due + ((finished - due).max(0) / period + 1) * period,
            0,
            msg,
        ),
        Ok(msg) => ("done", due, attempts + 1, msg),
        Err(error) => {
            diagnostics::report("jobs", 0, site().version, error).await;
            if attempts >= 2 {
                ("failed", due, attempts + 1, error.into())
            } else {
                ("queued", finished + 30, attempts + 1, error.into())
            }
        }
    };
    query("UPDATE maintenance_jobs SET state=$1,due=$2,attempts=$3,message=$4,updated=$5 WHERE id=$6 AND state='running'")
        .bind(state).bind(next).bind(tries).bind(message).bind(finished).bind(id).execute(pool).await?;
    Ok(true)
}

async fn rebuild_crop() -> Result<bool> {
    let Some((id,revision,x,y,raw))=sqlx::query_as::<_,(i64,i64,i64,i64,Vec<u8>)>(
        "SELECT q.id,q.revision,c.x,c.y,m.bytes FROM crop_queue q JOIN image_crops c ON c.id=q.id JOIN media m ON m.id=c.id WHERE q.attempts<3 ORDER BY q.attempts,q.id LIMIT 1"
    ).fetch_optional(&db().0).await? else{return Ok(false)};
    let presets = {
        let _guard = crate::SAVE.lock().await;
        site().crop_presets.clone()
    };
    let Some(crops) = crate::thumbnails::variants(raw, x as u32, y as u32, presets).await else {
        let changed =
            query("UPDATE crop_queue SET attempts=attempts+1 WHERE id=$1 AND revision=$2")
                .bind(id)
                .bind(revision)
                .execute(&db().0)
                .await?
                .rows_affected();
        if changed > 0 {
            diagnostics::report(
                "crop",
                id as u32,
                revision as u64,
                "Ошибка фонового кадрирования",
            )
            .await
        }
        return Ok(false);
    };
    let mut tx = db().0.begin().await?;
    // Manual cropping, removal or a later preset revision supersedes this work.
    if query("DELETE FROM crop_queue WHERE id=$1 AND revision=$2")
        .bind(id)
        .bind(revision)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        == 0
    {
        tx.rollback().await?;
        return Ok(true);
    }
    query("DELETE FROM named_crops WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for (name, bytes) in crops.custom {
        query("INSERT INTO named_crops(id,name,bytes) VALUES($1,$2,$3)")
            .bind(id)
            .bind(name)
            .bind(bytes)
            .execute(&mut *tx)
            .await?;
    }
    audit::record(
        &mut tx,
        "system",
        "media.regenerate",
        &format!("#{id}"),
        revision as u64,
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn worker() {
    loop {
        if crate::site::editorial::tick().await.is_err() {
            eprintln!("Editorial schedule unavailable")
        }
        match tick().await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(_) => eprintln!("Maintenance queue unavailable"),
        }
        match rebuild_crop().await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(_) => eprintln!("Crop queue unavailable"),
        }
        tokio::time::sleep(Duration::from_secs(2)).await
    }
}
