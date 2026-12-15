//! Only explicit object identifiers go in the journal. Never serialize requests.
use crate::{db, site, user};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{AnyConnection, AnyPool, Result, query, query_as, query_scalar};

pub async fn init(pool: &AnyPool, sqlite: bool) -> Result<()> {
    let key = if sqlite {
        "INTEGER PRIMARY KEY AUTOINCREMENT"
    } else {
        "BIGSERIAL PRIMARY KEY"
    };
    query(&format!("CREATE TABLE IF NOT EXISTS admin_audit(
        id {key},ts BIGINT NOT NULL,actor TEXT NOT NULL,action TEXT NOT NULL,
        target TEXT NOT NULL,revision BIGINT NOT NULL,outcome TEXT NOT NULL,search_key TEXT NOT NULL)"))
        .execute(pool).await?;
    query("CREATE TABLE IF NOT EXISTS file_versions(id BIGINT PRIMARY KEY,reference TEXT NOT NULL,path TEXT NOT NULL,actor TEXT NOT NULL,ts BIGINT NOT NULL,source TEXT NOT NULL)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS audit_by_actor ON admin_audit(actor,id)")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn record(
    conn: &mut AnyConnection,
    actor: &str,
    action: &str,
    target: &str,
    version: u64,
) -> Result<()> {
    insert(conn, actor, action, target, version, "done").await?;
    Ok(())
}

async fn insert(
    conn: &mut AnyConnection,
    actor: &str,
    action: &str,
    target: &str,
    version: u64,
    outcome: &str,
) -> Result<i64> {
    let target: String = target.chars().take(1050).collect();
    let search = format!("{actor} {action} {target}").to_lowercase();
    query_scalar(
        "INSERT INTO admin_audit(ts,actor,action,target,revision,outcome,search_key)
        VALUES($1,$2,$3,$4,$5,$6,$7) RETURNING id",
    )
    .bind(site::now() as i64)
    .bind(actor)
    .bind(action)
    .bind(target)
    .bind(version as i64)
    .bind(outcome)
    .bind(search)
    .fetch_one(conn)
    .await
}

pub async fn event(actor: &str, action: &str, target: &str) -> Result<()> {
    let mut conn = db().0.acquire().await?;
    record(&mut conn, actor, action, target, 0).await
}

// Filesystem writes cannot participate in SQL transactions. Persist intent first;
// an interrupted operation remains visible as pending rather than a false success.
pub async fn archive_file(actor: &str, reference: &str, path: &str, source: &str) -> Result<i64> {
    let mut tx = db().0.begin().await?;
    let id = insert(&mut tx, actor, "element.write", reference, 0, "pending").await?;
    query("INSERT INTO file_versions(id,reference,path,actor,ts,source) VALUES($1,$2,$3,$4,$5,$6)")
        .bind(id)
        .bind(reference)
        .bind(path)
        .bind(actor)
        .bind(site::now() as i64)
        .bind(source)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn start_file(actor: &str, action: &str, target: &str) -> Result<i64> {
    let mut conn = db().0.acquire().await?;
    insert(&mut conn, actor, action, target, 0, "pending").await
}
pub async fn finish_file(id: i64, ok: bool) -> Result<()> {
    query("UPDATE admin_audit SET outcome=$1 WHERE id=$2")
        .bind(if ok { "done" } else { "failed" })
        .bind(id)
        .execute(&db().0)
        .await?;
    Ok(())
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Filter {
    text: String,
    actor: String,
    category: String,
    outcome: String,
    before: Option<i64>,
    from: Option<i64>,
    until: Option<i64>,
}

fn literal(s: &str) -> String {
    s.replace('!', "!!").replace('%', "!%").replace('_', "!_")
}

type Row = (i64, i64, String, String, String, i64, String);
async fn read(pool: &AnyPool, f: Filter) -> Result<Value> {
    let pattern = format!("%{}%", literal(&f.text.trim().to_lowercase()));
    let prefix = if f.category.is_empty() {
        "%".into()
    } else {
        format!("{}.%", literal(&f.category))
    };
    let mut rows: Vec<Row> = query_as(
        "SELECT id,ts,actor,action,target,revision,outcome FROM admin_audit
         WHERE id<$1 AND ts>=$2 AND ts<$3 AND ($4='' OR actor=$4)
         AND action LIKE $5 ESCAPE '!' AND search_key LIKE $6 ESCAPE '!'
         AND ($7='' OR outcome=$7) ORDER BY id DESC LIMIT 51",
    )
    .bind(f.before.unwrap_or(i64::MAX))
    .bind(f.from.unwrap_or(0))
    .bind(f.until.unwrap_or(i64::MAX))
    .bind(f.actor.trim())
    .bind(prefix)
    .bind(pattern)
    .bind(f.outcome)
    .fetch_all(pool)
    .await?;
    let has_more = rows.len() > 50;
    rows.truncate(50);
    let events:Vec<_>=rows.into_iter().map(|(id,ts,actor,action,target,revision,outcome)|
        json!({"id":id,"ts":ts,"actor":actor,"action":action,"target":target,"version":revision,"outcome":outcome})).collect();
    Ok(json!({"events":events,"more":has_more}))
}

pub async fn search(s: Session, Json(f): Json<Filter>) -> Response {
    if !user(&s).await.is_some_and(|u| u.admin()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !matches!(f.outcome.as_str(), "" | "pending" | "done" | "failed")
        || f.text.len() > 512
        || f.actor.len() > 128
        || f.category.len() > 64
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match read(&db().0, f).await {
        Ok(v) => ([("cache-control", "no-store")], Json(v)).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub async fn expire(conn: &mut AnyConnection, days: u32) -> Result<u64> {
    if !(1..=36500).contains(&days) {
        return Err(sqlx::Error::Protocol("Invalid TERRA_AUDIT_DAYS".into()));
    }
    let cutoff = site::now() as i64 - i64::from(days) * 86400;
    let n=query("DELETE FROM admin_audit WHERE id IN (SELECT id FROM admin_audit WHERE ts<$1 AND outcome<>'pending' ORDER BY id LIMIT 10000)")
        .bind(cutoff).execute(&mut *conn).await?.rows_affected();
    if n > 0 {
        record(
            conn,
            "system",
            "system.audit_expire",
            &format!("days={days} rows={n}"),
            0,
        )
        .await?
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn journal_is_transactional_and_searches_literal_text() {
        let (store, _) = crate::store::Store::init("sqlite::memory:", || {
            serde_json::from_str(include_str!("../demo.json")).unwrap()
        })
        .await
        .unwrap();
        let mut tx = store.0.begin().await.unwrap();
        record(&mut tx, "root", "resource.update", "#1", 2)
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        let mut conn = store.0.acquire().await.unwrap();
        record(&mut conn, "Катя", "file.move", "100%_A", 0)
            .await
            .unwrap();
        drop(conn);
        let all = read(&store.0, Filter::default()).await.unwrap();
        assert_eq!(all["events"].as_array().unwrap().len(), 1);
        let found = read(
            &store.0,
            Filter {
                text: "КАТЯ".into(),
                category: "file".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(found, all);
        let absent = read(
            &store.0,
            Filter {
                text: "100%_B".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(absent["events"], json!([]));
        let mut tx = store.0.begin().await.unwrap();
        insert(&mut tx, "root", "file.move", "pending", 0, "pending")
            .await
            .unwrap();
        query("UPDATE admin_audit SET ts=1")
            .execute(&mut *tx)
            .await
            .unwrap();
        assert!(expire(&mut tx, 0).await.is_err());
        assert_eq!(expire(&mut tx, 30).await.unwrap(), 1);
        tx.commit().await.unwrap();
        let data = read(&store.0, Filter::default()).await.unwrap();
        assert_eq!(data["events"][0]["action"], "system.audit_expire");
        assert_eq!(data["events"][1]["outcome"], "pending");
    }
}
