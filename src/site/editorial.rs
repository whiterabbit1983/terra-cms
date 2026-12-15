//! Shared work-in-progress, deliberately outside the published Site.
use super::{Page, Resource, now};
use crate::{db, store::digest};
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{query, query_scalar};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    action: String,
    page: u32,
    #[serde(default)]
    token: String,
    #[serde(default)]
    base: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    content: String,
}

#[derive(Serialize, Deserialize)]
struct Draft {
    token: String,
    base: String,
    title: String,
    content: String,
    author: String,
    ts: u64,
}

fn fingerprint(page: &Page) -> String {
    digest(&serde_json::to_string(page).unwrap())
}

async fn load(id: u32) -> sqlx::Result<Option<Draft>> {
    query_scalar::<_, String>("SELECT data FROM editorial WHERE page=$1")
        .bind(i64::from(id))
        .fetch_optional(&db().0)
        .await?
        .map(|s| serde_json::from_str(&s).map_err(|e| sqlx::Error::Decode(Box::new(e))))
        .transpose()
}

async fn execute(s: Session, req: Request) -> sqlx::Result<Response> {
    let _guard = crate::SAVE.lock().await;
    let Some(u) = crate::user(&s).await.filter(|u| u.editor()) else {
        return Ok(Code::FORBIDDEN.into_response());
    };
    let site = crate::site();
    let id = req.page;
    let Some(p) = site
        .by_id(id)
        .filter(|p| site.can_draft(&u.role, id) && p.published && p.resource == Resource::Document)
    else {
        return Ok(Code::NOT_FOUND.into_response());
    };
    let draft = load(id).await?;
    let base = fingerprint(p);
    let stale = draft.as_ref().is_some_and(|d| d.base != base);
    if req.action == "read" {
        return Ok(([("cache-control","no-store")],Json(json!({"draft":draft,"live":{"base":base,"title":p.title,"content":p.content},"stale":stale}))).into_response());
    }
    if draft.as_ref().map_or("", |d| &d.token) != req.token {
        return Ok(Code::CONFLICT.into_response());
    }
    let next = match req.action.as_str() {
        "discard" if draft.is_some() => None,
        "save" => {
            if req.base != base || stale {
                return Ok(Code::CONFLICT.into_response());
            }
            if req.title.trim().is_empty()
                || req.title.len() > 4096
                || req.content.len() > 1_000_000
            {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            let mut next = site.as_ref().clone();
            let page = next.pages.iter_mut().find(|q| q.id == id).unwrap();
            page.title.clone_from(&req.title);
            page.content.clone_from(&req.content);
            if !u.admin()
                && (!site.permits(&next, &u.role) || site.check_forms(&next, &u.role).is_err())
            {
                return Ok(Code::FORBIDDEN.into_response());
            }
            Some(Draft {
                token: String::new(),
                author: u.name.clone(),
                ts: now(),
                base,
                title: req.title,
                content: req.content,
            })
        }
        _ => return Ok(Code::BAD_REQUEST.into_response()),
    };
    let mut tx = db().0.begin().await?;
    if let Some(mut work) = next {
        work.token = format!("{:032x}", rand::random::<u128>());
        query("INSERT INTO editorial(page,data) VALUES($1,$2) ON CONFLICT(page) DO UPDATE SET data=excluded.data").bind(i64::from(id)).bind(serde_json::to_string(&work).unwrap()).execute(&mut *tx).await?;
    } else {
        query("DELETE FROM editorial WHERE page=$1")
            .bind(i64::from(id))
            .execute(&mut *tx)
            .await?;
    }
    crate::audit::record(
        &mut tx,
        &u.name,
        &format!("editorial.{}", req.action),
        &id.to_string(),
        site.version,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(true).into_response())
}

pub async fn manage(s: Session, Json(req): Json<Request>) -> Response {
    execute(s, req)
        .await
        .unwrap_or_else(|_| Code::INTERNAL_SERVER_ERROR.into_response())
}
