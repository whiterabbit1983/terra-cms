//! Transactional commit notifications. Only the single writer dispatches them.
use crate::{audit, db, packages, site};
use serde_json::json;
use sqlx::{AnyConnection, AnyPool, Result, query, query_as};

pub async fn init(pool: &AnyPool) -> Result<()> {
    query("CREATE TABLE IF NOT EXISTS deliveries(id TEXT PRIMARY KEY,revision BIGINT NOT NULL,recipient TEXT NOT NULL,pin TEXT NOT NULL,body TEXT NOT NULL,due BIGINT NOT NULL,attempts BIGINT NOT NULL,state TEXT NOT NULL)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS delivery_due ON deliveries(state,due)")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn enqueue(
    conn: &mut AnyConnection,
    revision: u64,
    changes: &[(&str, String)],
) -> Result<()> {
    let mut recipients = packages::listeners();
    recipients.extend(crate::webhook::subscriber());
    if recipients.is_empty() {
        return Ok(());
    }
    let mut counts = std::collections::BTreeMap::new();
    for (event, _) in changes {
        *counts.entry(event).or_insert(0u64) += 1;
    }
    let now = site::now() as i64;
    for (recipient, pin) in recipients {
        let id = format!("{:032x}", rand::random::<u128>());
        let body = json!({"id":id,"version":revision,"ts":now,"changes":counts}).to_string();
        query("INSERT INTO deliveries(id,revision,recipient,pin,body,due,attempts,state) VALUES($1,$2,$3,$4,$5,$6,0,'queued')")
        .bind(id).bind(revision as i64).bind(recipient).bind(pin).bind(body).bind(now).execute(&mut *conn).await?;
    }
    Ok(())
}

async fn tick(mail: bool) -> Result<bool> {
    let now = site::now() as i64;
    let Some((id,v,name,pin,body,attempts))=query_as::<_,(String,i64,String,String,String,i64)>("SELECT id,revision,recipient,pin,body,attempts FROM deliveries WHERE state='queued' AND due<=$1 AND revision<=$2 AND ((recipient=$3 AND CAST($4 AS BIGINT)=1) OR (recipient<>$3 AND CAST($4 AS BIGINT)=0)) ORDER BY revision,id LIMIT 1").bind(now).bind(site().version as i64).bind(crate::recovery::FORM_MAIL).bind(i64::from(mail)).fetch_optional(&db().0).await? else{return Ok(false)};
    let ok = if name == crate::recovery::FORM_MAIL {
        crate::recovery::deliver_form(&pin, body).await
    } else if name == crate::webhook::TARGET {
        crate::webhook::send(&pin, &body).await
    } else {
        packages::notify(&name, &pin, &body)
    };
    let mut tx = db().0.begin().await?;
    if ok {
        query("DELETE FROM deliveries WHERE id=$1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    } else {
        query("UPDATE deliveries SET state=$1,attempts=attempts+1,due=$2 WHERE id=$3")
            .bind(if attempts >= 2 { "failed" } else { "queued" })
            .bind(site::now() as i64 + if attempts == 0 { 1 } else { 3 })
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }
    audit::record(
        &mut tx,
        "system",
        if ok {
            "delivery.done"
        } else if attempts < 2 {
            "delivery.retrying"
        } else {
            "delivery.failed"
        },
        &format!("{name} {id}"),
        v as u64,
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub enum Command {
    List,
    Summary,
    Retry { id: String },
    Discard { id: String },
}

pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = crate::user(&s).await.filter(|u| u.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    match run(cmd, &u.name).await {
        Ok(data) => ([("cache-control", "no-store")], Json(data)).into_response(),
        Err(sqlx::Error::RowNotFound) => StatusCode::CONFLICT.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
async fn run(cmd: Command, actor: &str) -> Result<serde_json::Value> {
    let (id, action, sql) = match cmd {
        Command::Summary => {
            let rows = query_as::<_, (String, i64, i64)>(
                "SELECT state,COUNT(*),MIN(due) FROM deliveries GROUP BY state ORDER BY state",
            )
            .fetch_all(&db().0)
            .await?;
            return Ok(json!(
                rows.into_iter()
                    .map(|(state, count, due)| json!({"state":state,"count":count,"due":due}))
                    .collect::<Vec<_>>()
            ));
        }
        Command::List => {
            let rows=query_as::<_,(String,i64,String,i64,i64,String)>("SELECT id,revision,recipient,due,attempts,state FROM deliveries ORDER BY state,revision,id LIMIT 100").fetch_all(&db().0).await?;
            return Ok(json!(rows.into_iter().map(|(id,version,recipient,due,attempts,state)|json!({"id":id,"version":version,"recipient":recipient,"due":due,"attempts":attempts,"state":state})).collect::<Vec<_>>()));
        }
        Command::Retry { id } => (
            id,
            "delivery.retry",
            "UPDATE deliveries SET attempts=0,state='queued',due=0 WHERE id=$1 AND state='failed'",
        ),
        Command::Discard { id } => (
            id,
            "delivery.discard",
            "DELETE FROM deliveries WHERE id=$1 AND state='failed'",
        ),
    };
    let mut tx = db().0.begin().await?;
    if query(sql)
        .bind(&id)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        != 1
    {
        return Err(sqlx::Error::RowNotFound);
    }
    audit::record(&mut tx, actor, action, &id, 0).await?;
    tx.commit().await?;
    Ok(json!(true))
}

pub async fn worker(mail: bool) {
    loop {
        match tick(mail).await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(_) => eprintln!("Delivery queue unavailable"),
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}
