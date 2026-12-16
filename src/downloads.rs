//! Private attachments are never resolved by the public file or media routes.
use crate::{audit, db, files, site::customize::valid_groups, user, visitors};
use axum::{
    Json,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use laravel::prelude::{Router, Session};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{AnyPool, Result, query, query_as, query_scalar};

pub async fn init(pool: &AnyPool, sqlite: bool) -> Result<()> {
    let binary = if sqlite { "BLOB" } else { "BYTEA" };
    query(sqlx::AssertSqlSafe(format!("CREATE TABLE IF NOT EXISTS downloads(id TEXT PRIMARY KEY,name TEXT NOT NULL,audience TEXT NOT NULL,bytes {binary} NOT NULL)"))).execute(pool).await?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Command {
    List,
    Upload {
        name: String,
        groups: Vec<String>,
        data: String,
    },
    Assign {
        id: String,
        groups: Vec<String>,
    },
    Delete {
        id: String,
    },
}

async fn change(actor: &str, cmd: Command) -> Result<Value> {
    let pool = &db().0;
    if matches!(cmd, Command::List) {
        let rows = query_as::<_, (String, String, String, i64)>(
            "SELECT id,name,audience,CAST(length(bytes) AS BIGINT) FROM downloads ORDER BY name,id",
        )
        .fetch_all(pool)
        .await?;
        let mut list = Vec::new();
        for (id, name, raw, size) in rows {
            let groups: Vec<String> =
                serde_json::from_str(&raw).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
            list.push(json!({"id":id,"name":name,"groups":groups,"size":size}));
        }
        return Ok(json!(list));
    }
    let mut tx = pool.begin().await?;
    let (action, id, name) = match cmd {
        Command::List => unreachable!(),
        Command::Upload { name, groups, data } => {
            let bytes = STANDARD
                .decode(data)
                .map_err(|_| sqlx::Error::Protocol("invalid encoding".into()))?;
            if bytes.is_empty() || bytes.len() > files::LIMIT {
                return Err(sqlx::Error::Protocol("invalid size".into()));
            }
            let id = format!("{:032x}", rand::random::<u128>());
            query("INSERT INTO downloads(id,name,audience,bytes) VALUES($1,$2,$3,$4)")
                .bind(&id)
                .bind(&name)
                .bind(json!(groups).to_string())
                .bind(bytes)
                .execute(&mut *tx)
                .await?;
            ("download.upload", id, name)
        }
        Command::Assign { id, groups } => {
            let name = query_scalar::<_, String>(
                "UPDATE downloads SET audience=$1 WHERE id=$2 RETURNING name",
            )
            .bind(json!(groups).to_string())
            .bind(&id)
            .fetch_one(&mut *tx)
            .await?;
            ("download.groups", id, name)
        }
        Command::Delete { id } => {
            let name =
                query_scalar::<_, String>("DELETE FROM downloads WHERE id=$1 RETURNING name")
                    .bind(&id)
                    .fetch_one(&mut *tx)
                    .await?;
            ("download.delete", id, name)
        }
    };
    audit::record(&mut tx, actor, action, &format!("{name} · {id}"), 0).await?;
    tx.commit().await?;
    Ok(json!({"id":id}))
}

async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if let Command::Upload { groups, .. } | Command::Assign { groups, .. } = &cmd
        && (groups.is_empty() || !valid_groups(groups, false))
    {
        return (
            StatusCode::BAD_REQUEST,
            "Укажите хотя бы одну группу посетителей без *",
        )
            .into_response();
    }
    if let Command::Upload { name, .. } = &cmd {
        if name.len() > 200
            || name.contains('/')
            || !files::valid(name)
            || files::mime(name).is_none()
        {
            return (StatusCode::BAD_REQUEST,"Проверьте расширение и имя файла. Используйте буквы, цифры, дефис, точку и подчёркивание.").into_response();
        }
        if crate::packages::validate("upload", name.clone()).is_err() {
            return StatusCode::UNPROCESSABLE_ENTITY.into_response();
        }
    }
    match change(&u.name, cmd).await {
        Ok(v) => ([("cache-control", "no-store")], Json(v)).into_response(),
        Err(sqlx::Error::RowNotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(sqlx::Error::Protocol(_)) => {
            (StatusCode::BAD_REQUEST, "Проверьте файл (до 1 МБ)").into_response()
        }
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn fetch(s: &Session, id: &str) -> Result<Option<Response>> {
    let Some(visitor) = visitors::current(s).await? else {
        return Ok(None);
    };
    let pool = &db().0;
    let Some(raw) = query_scalar::<_, String>("SELECT audience FROM downloads WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await?
    else {
        return Ok(None);
    };
    let groups: Vec<String> =
        serde_json::from_str(&raw).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
    if !groups.iter().any(|g| visitor.groups.contains(g)) {
        return Ok(None);
    }
    // Recheck the exact ACL while reading the bytes in case it changed.
    let Some((name, bytes)) = query_as::<_, (String, Vec<u8>)>(
        "SELECT name,bytes FROM downloads WHERE id=$1 AND audience=$2",
    )
    .bind(id)
    .bind(raw)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };
    let encoded: String = name.bytes().map(|b| format!("%{b:02X}")).collect();
    let disposition = format!("attachment; filename*=UTF-8''{encoded}");
    Ok(Some(
        (
            [
                ("content-type", "application/octet-stream"),
                ("content-disposition", disposition.as_str()),
                ("x-content-type-options", "nosniff"),
                ("content-security-policy", "default-src 'none'; sandbox"),
            ],
            bytes,
        )
            .into_response(),
    ))
}

async fn download(s: Session, Path(id): Path<String>) -> Response {
    let mut response = match fetch(&s, &id).await {
        Ok(Some(file)) => file,
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    response.headers_mut().insert(
        "cache-control",
        axum::http::HeaderValue::from_static("private, no-store"),
    );
    response
}

pub fn routes(r: &mut Router) {
    r.post("/admin/downloads", manage);
    r.get("/account/download/{id}", download);
}
