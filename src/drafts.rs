//! Private recovery copies, not site revisions or publication requests.
use crate::{
    db, sessions,
    site::{self, Site},
    store::digest,
    user,
};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{AnyPool, Result, query, query_as, query_scalar};
use std::collections::BTreeMap;

pub(crate) const TTL: i64 = 7 * 86400;
pub async fn init(pool: &AnyPool) -> Result<()> {
    query("CREATE TABLE IF NOT EXISTS autosaves(owner TEXT NOT NULL,tab TEXT NOT NULL,page BIGINT NOT NULL,base BIGINT NOT NULL,updated BIGINT NOT NULL,title TEXT NOT NULL,data TEXT NOT NULL,PRIMARY KEY(owner,tab,page))").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS autosaves_age ON autosaves(updated)")
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Deserialize, Serialize)]
pub struct Copy {
    title: String,
    content: String,
    fields: BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Command {
    List,
    Store {
        id: u32,
        tab: String,
        base: i64,
        copy: Copy,
    },
    Read {
        id: u32,
        tab: String,
    },
    Delete {
        id: u32,
        tab: String,
    },
}

async fn execute(site: &Site, role: &str, owner: &str, op: Command) -> Result<Value> {
    let pool = &db().0;
    let now = site::now() as i64;
    let cutoff = now - TTL;
    let allowed = |id| site.can_draft(role, id);
    match op {
        Command::List => {
            let rows=query_as::<_,(i64,String,i64,i64,String)>("SELECT page,tab,base,updated,title FROM autosaves WHERE owner=$1 AND updated>$2 ORDER BY updated DESC").bind(owner).bind(cutoff).fetch_all(pool).await?;
            Ok(Value::Array(rows.into_iter().filter(|r|allowed(r.0 as u32)).map(|(id,tab,base,updated,title)|json!({"id":id,"tab":tab,"base":base,"updated":updated,"title":title})).collect()))
        }
        Command::Store {
            id,
            tab,
            base,
            copy,
        } if allowed(id)
            && tab.len() == 32
            && tab.bytes().all(|b| b.is_ascii_hexdigit())
            && base > 0
            && base <= site.version as i64 =>
        {
            let data = json!(copy).to_string();
            if data.len() > 1_000_000 {
                return Err(sqlx::Error::Protocol("size".into()));
            }
            let mut tx = pool.begin().await?;
            query("DELETE FROM autosaves WHERE updated<=$1")
                .bind(cutoff)
                .execute(&mut *tx)
                .await?;
            let first:i64=query_scalar("SELECT COALESCE(MIN(version),0) FROM resource_versions WHERE resource_id=$1 AND version>COALESCE((SELECT MAX(version) FROM resource_versions WHERE resource_id=$1 AND data=''),-1)").bind(i64::from(id)).fetch_one(&mut *tx).await?;
            if base < first {
                return Err(sqlx::Error::RowNotFound);
            }
            query("INSERT INTO autosaves(owner,tab,page,base,updated,title,data) VALUES($1,$2,$3,$4,$5,$6,$7)
                ON CONFLICT(owner,tab,page) DO UPDATE SET base=excluded.base,updated=excluded.updated,title=excluded.title,data=excluded.data")
                .bind(owner).bind(tab).bind(i64::from(id)).bind(base).bind(now).bind(copy.title.chars().take(100).collect::<String>()).bind(data).execute(&mut *tx).await?;
            let count: i64 = query_scalar("SELECT COUNT(*) FROM autosaves WHERE owner=$1")
                .bind(owner)
                .fetch_one(&mut *tx)
                .await?;
            if count > 50 {
                return Err(sqlx::Error::Protocol("count".into()));
            }
            tx.commit().await?;
            Ok(json!(true))
        }
        Command::Read { id, tab } if allowed(id) => {
            let raw = query_scalar::<_, String>(
                "SELECT data FROM autosaves WHERE owner=$1 AND tab=$2 AND page=$3 AND updated>$4",
            )
            .bind(owner)
            .bind(tab)
            .bind(i64::from(id))
            .bind(cutoff)
            .fetch_one(pool)
            .await?;
            serde_json::from_str(&raw).map_err(|e| sqlx::Error::Decode(Box::new(e)))
        }
        Command::Delete { id, tab } => {
            query("DELETE FROM autosaves WHERE owner=$1 AND tab=$2 AND page=$3")
                .bind(owner)
                .bind(tab)
                .bind(i64::from(id))
                .execute(pool)
                .await?;
            Ok(json!(true))
        }
        _ => Err(sqlx::Error::RowNotFound),
    }
}

pub async fn manage(s: Session, Json(op): Json<Command>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(u) = user(&s).await.filter(|v| v.editor() && v.allows("drafts")) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let Ok(Some(key)) = sessions::credential(&s, sessions::MANAGER).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let owner = digest(&format!("draft:{key}"));
    match execute(&crate::site(), &u.role, &owner, op).await {
        Ok(v) => ([("cache-control", "private, no-store")], Json(v)).into_response(),
        Err(sqlx::Error::RowNotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(sqlx::Error::Protocol(_)) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "Лимит: 50 автокопий до 1 МБ каждая",
        )
            .into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
