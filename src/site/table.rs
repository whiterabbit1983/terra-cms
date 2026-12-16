use super::Site;
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::{Deserialize, Serialize};
use serde_json::json;
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Filter {
    // fields
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    version: Option<u64>,
    offset: Option<usize>,
    limit: Option<usize>,
    #[serde(default)]
    filter: Filter,
}
impl Filter {
    fn rows<'a>(&self, site: &'a Site, role: &str) -> Result<std::borrow::Cow<'a, [usize]>, Code> {
        let index = site.branch_index(role);
        Ok(std::borrow::Cow::Owned(index.visible.clone()))
    }
}
pub async fn list(s: Session, Json(req): Json<Query>) -> Response {
    let Some(u) = crate::user(&s).await else {
        return Code::UNAUTHORIZED.into_response();
    };
    let site = crate::site();
    if req.version.is_some_and(|v| v != site.version) {
        return Code::CONFLICT.into_response();
    }
    let limit = req.limit.unwrap_or(25);
    if !(1..=100).contains(&limit) {
        return Code::BAD_REQUEST.into_response();
    }
    let offset = req.offset.unwrap_or_default();
    let rows = match req.filter.rows(&site, &u.role) {
        Ok(v) => v,
        Err(e) => return e.into_response(),
    };
    let pages=rows.iter().skip(offset).take(limit).map(|i|{
let p=&site.pages[*i];json!({"id":p.id,"title":p.title,"slug":p.slug,"template":p.template,"published":p.published})
}).collect::<Vec<_>>();
    (
        [("cache-control", "no-store")],
        Json(json!({"version":site.version,"pages":pages,"total":rows.len(),"admin":u.admin()})),
    )
        .into_response()
}
