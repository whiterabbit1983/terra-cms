//! Rotate generated credentials, never accept a weak replacement secret.
use crate::{
    audit, db,
    sessions::{self, MANAGER, VISITOR},
    store::digest,
    user, visitors,
};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::{Router, Session};
use serde::Deserialize;
use serde_json::json;
use sqlx::{Result, query};

#[derive(Deserialize)]
struct Change {
    password: String,
}
#[derive(Deserialize)]
struct Reset {
    name: String,
    kind: String,
}

async fn rotate(actor: &str, kind: &str, name: &str, expected: Option<String>) -> Result<String> {
    let sql = match kind {
        MANAGER => "UPDATE accounts SET token=$1 WHERE name=$2 AND ($3='' OR token=$3)",
        VISITOR => "UPDATE visitors SET token=$1 WHERE name=$2 AND ($3='' OR token=$3)",
        _ => return Err(sqlx::Error::RowNotFound),
    };
    let key = format!(
        "{:032x}{:032x}",
        rand::random::<u128>(),
        rand::random::<u128>()
    );
    let _guard = crate::recovery::LOCK.lock().await;
    let mut tx = db().0.begin().await?;
    let op = if expected.is_some() {
        "change"
    } else {
        "reset"
    };
    let n = query(sql)
        .bind(digest(&key))
        .bind(name)
        .bind(expected.unwrap_or_default())
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n != 1 {
        return Err(sqlx::Error::RowNotFound);
    }
    crate::recovery::invalidate(&mut tx, kind, name, op == "reset").await?;
    sessions::clear(&mut tx, kind, name).await?;
    audit::record(&mut tx, actor, &format!("{kind}.{op}"), name, 0).await?;
    tx.commit().await?;
    Ok(key)
}

fn response(result: Result<String>) -> Response {
    match result {
        Ok(key) => (
            [("cache-control", "private, no-store")],
            Json(json!({"key":key})),
        )
            .into_response(),
        Err(sqlx::Error::RowNotFound) => (
            StatusCode::CONFLICT,
            "Проверьте текущий пароль и учётную запись",
        )
            .into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn manager(s: Session, Json(input): Json<Change>) -> Response {
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if u.name == "root" {
        return (StatusCode::FORBIDDEN, "Ключ владельца меняется на сервере").into_response();
    }
    response(rotate(&u.name, MANAGER, &u.name, Some(digest(&input.password))).await)
}
async fn visitor(s: Session, Json(input): Json<Change>) -> Response {
    let Ok(Some(v)) = visitors::current(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    response(
        rotate(
            &format!("visitor:{}", v.name),
            VISITOR,
            &v.name,
            Some(digest(&input.password)),
        )
        .await,
    )
}
async fn reset(s: Session, Json(input): Json<Reset>) -> Response {
    let Some(u) = user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if input.kind == MANAGER && (input.name == "root" || input.name == u.name) {
        return StatusCode::FORBIDDEN.into_response();
    }
    response(rotate(&u.name, &input.kind, &input.name, None).await)
}

pub fn routes(r: &mut Router) {
    r.post("/admin/password", manager);
    r.post("/admin/reset", reset);
    r.post("/account/password", visitor);
}
