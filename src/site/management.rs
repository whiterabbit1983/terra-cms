//! Session-based, versioned resource API. No template or account data in responses.
use super::{
    Site,
    resources::{Operation, Request},
};
use crate::{site, user};
use axum::{
    Json,
    extract::{Path, Query},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::{Router, Session};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Filter {
    offset: usize,
    limit: Option<usize>,
    parent: Option<u32>,
    deleted: bool,
    version: Option<u64>,
}

fn reply(data: Value) -> Response {
    ([("cache-control", "private, no-store")], Json(data)).into_response()
}

async fn session(s: Session) -> Response {
    let identity = user(&s).await.map(|u| json!({"name":u.name,"role":u.role}));
    reply(json!({"csrf":s.token(),"user":identity}))
}

async fn list(s: Session, Query(filter): Query<Filter>) -> Response {
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let site = site();
    if filter
        .version
        .is_some_and(|version| version != site.version)
    {
        return StatusCode::CONFLICT.into_response();
    }
    let limit = filter.limit.unwrap_or(25);
    if !(1..=100).contains(&limit) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let mut pages = site
        .pages
        .iter()
        .filter(|p| {
            p.deleted == filter.deleted
                && filter.parent.is_none_or(|id| p.parent == id)
                && site.readable(&u.role, p)
        })
        .skip(filter.offset);
    let entries: Vec<_> = pages
        .by_ref()
        .take(limit)
        .map(|p| {
            json!({
                "id":p.id,"parent":p.parent,"slug":p.slug,"title":p.title,
                "template":p.template,"published":p.published,"deleted":p.deleted
            })
        })
        .collect();
    let next = pages.next().map(|_| filter.offset + limit);
    reply(json!({"version":site.version,"pages":entries,"next":next}))
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Branch {
    parent: u32,
    offset: usize,
    version: Option<u64>,
    q: String,
}

async fn tree(s: Session, Query(filter): Query<Branch>) -> Response {
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let site = site();
    if filter.version.is_some_and(|v| v != site.version) {
        return StatusCode::CONFLICT.into_response();
    }
    if filter.q.len() > 256 {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let q = filter.q.trim().to_lowercase();
    let allowed: std::collections::HashSet<_> = site
        .pages
        .iter()
        .filter(|p| !p.deleted && site.readable(&u.role, p))
        .map(|p| p.id)
        .collect();
    let parents: std::collections::HashSet<_> = site
        .pages
        .iter()
        .filter(|p| allowed.contains(&p.id))
        .map(|p| p.parent)
        .collect();
    let mut pages = site
        .pages
        .iter()
        .filter(|p| {
            allowed.contains(&p.id)
                && if q.is_empty() {
                    if filter.parent == 0 {
                        !allowed.contains(&p.parent)
                    } else {
                        filter.parent == p.parent && allowed.contains(&p.parent)
                    }
                } else {
                    p.title.to_lowercase().contains(&q) || q == format!("#{}", p.id)
                }
        })
        .skip(filter.offset);
    let entries: Vec<_> = pages
        .by_ref()
        .take(50)
        .map(|p| json!({"id":p.id,"title":p.title,"children":parents.contains(&p.id)}))
        .collect();
    let next = pages.next().map(|_| filter.offset + 50);
    reply(json!({"version":site.version,"pages":entries,"next":next}))
}

async fn detail(s: Session, Path(id): Path<u32>) -> Response {
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let site = site();
    match site
        .pages
        .iter()
        .find(|p| p.id == id && site.readable(&u.role, p))
    {
        Some(page) => reply(json!({"version":site.version,"page":page})),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

impl Site {
    pub(crate) fn api_scope(&self, role: &str, op: &Operation) -> bool {
        let allowed = |id| {
            self.pages
                .iter()
                .any(|p| p.id == id && self.readable(role, p))
        };
        match op {
            Operation::Save { page, .. } => {
                if self.pages.iter().any(|p| p.id == page.id) {
                    allowed(page.id)
                } else {
                    allowed(page.parent)
                }
            }
            Operation::Batch { ids, parent, .. } => {
                ids.iter().all(|id| allowed(*id)) && parent.is_none_or(allowed)
            }
            Operation::Place { id, target, .. } => allowed(*id) && allowed(*target),
        }
    }
}

async fn write(s: Session, Json(req): Json<Request>) -> Response {
    let mut response = crate::write_resources(s, req, false).await;
    response
        .headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    response
}

pub fn routes(r: &mut Router) {
    r.get("/admin/v1/session", session);
    r.post("/admin/v1/login", crate::login);
    r.post("/admin/v1/logout", crate::logout);
    r.get("/admin/v1/pages", list);
    r.get("/admin/v1/tree", tree);
    r.get("/admin/v1/pages/{id}", detail);
    r.post("/admin/v1/pages", write);
}
