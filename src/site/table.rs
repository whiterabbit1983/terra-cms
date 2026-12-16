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
    parent: Option<u32>,
    template: String,
    published: Option<bool>,
    menu: Option<bool>,
    sort: Vec<String>,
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
    fn rows<'a>(
        &self,
        site: &Site,
        visible: &'a [usize],
    ) -> Result<std::borrow::Cow<'a, [usize]>, Code> {
        use std::borrow::Cow;
        if self.template.len() > 256 {
            return Err(Code::BAD_REQUEST);
        }
        let mut rows = Cow::Borrowed(visible);
        if self.parent.is_some()
            || self.published.is_some()
            || self.menu.is_some()
            || !self.template.is_empty()
        {
            rows.to_mut().retain(|i| {
                let p = &site.pages[*i];
                self.parent.is_none_or(|v| p.parent == v)
                    && self.published.is_none_or(|v| p.published == v)
                    && self.menu.is_none_or(|v| p.menu == v)
                    && (self.template.is_empty() || p.template == self.template)
            })
        }
        // search
        if !self.sort.is_empty() {
            if self.sort.len() > 2 {
                return Err(Code::BAD_REQUEST);
            }
            let mut keys = Vec::new();
            for spec in &self.sort {
                let key = spec.strip_prefix('-').unwrap_or(spec);
                if !matches!(
                    key,
                    "id" | "title" | "slug" | "template" | "published" | "parent"
                ) || keys.iter().any(|(k, _)| *k == key)
                {
                    return Err(Code::BAD_REQUEST);
                }
                keys.push((key, spec.starts_with('-')));
            }
            rows.to_mut().sort_unstable_by(|a, b| {
                let a = &site.pages[*a];
                let b = &site.pages[*b];
                for &(k, desc) in &keys {
                    let cmp = match k {
                        "id" => a.id.cmp(&b.id),
                        "slug" => a.slug.cmp(&b.slug),
                        "template" => a.template.cmp(&b.template),
                        "parent" => a.parent.cmp(&b.parent),
                        "published" => a.published.cmp(&b.published),
                        _ => a.title.cmp(&b.title),
                    };
                    if !cmp.is_eq() {
                        return if desc { cmp.reverse() } else { cmp };
                    }
                }
                a.id.cmp(&b.id)
            })
        }
        Ok(rows)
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
    let index = site.branch_index(&u.role);
    let rows = match req.filter.rows(&site, &index.visible) {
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
