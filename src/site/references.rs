//! Advisory static references; never a permission or deletion decision.
use super::{Site, branches::inline_links};
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde_json::json;

#[derive(serde::Deserialize)]
pub struct Query {
    version: u64,
    id: u32,
    #[serde(default)]
    offset: usize,
}

fn scan(
    site: &Site,
    edges: &mut Vec<(u32, String)>,
    budget: &mut usize,
    key: &str,
    text: &str,
) -> bool {
    if text.len() > *budget {
        return false;
    }
    *budget -= text.len();
    let routes = site.lookup.routes.as_ref().unwrap();
    let markdown = inline_links(text).map(|(_, path)| path);
    let html = ["href=\"", "href='"].into_iter().flat_map(|prefix| {
        text.split(prefix)
            .skip(1)
            .filter_map(|s| s.split(['\'', '"', '?', '#']).next())
    });
    let tags = text
        .split("[[~")
        .skip(1)
        .filter_map(|s| s.split_once("]]")?.0.parse::<u32>().ok());
    for id in markdown
        .chain(html)
        .filter_map(|path| routes.get(path).copied())
        .chain(tags)
    {
        if edges.len() >= 500_000 {
            return false;
        }
        edges.push((id, key.to_owned()))
    }
    true
}
async fn build(site: &Site) -> Result<Option<Vec<(u32, String)>>, Code> {
    let mut edges = Vec::new();
    let mut budget = 64_000_000;
    for p in &site.pages {
        if p.deleted {
            continue;
        }
        let body = if let Some(hash) = site.deferred.get(&p.id) {
            crate::db()
                .document_body(hash)
                .await
                .map_err(|_| Code::SERVICE_UNAVAILABLE)?
        } else {
            p.content.clone()
        };
        if !scan(
            site,
            &mut edges,
            &mut budget,
            &format!("page:{}", p.id),
            &body,
        ) {
            return Ok(None);
        }
    }
    for (kind, items) in [("templates", &site.templates), ("chunks", &site.chunks)] {
        for (name, text) in items {
            let key = format!("{kind}:{name}");
            if !site.element_files.contains_key(&key)
                && !scan(site, &mut edges, &mut budget, &key, text)
            {
                return Ok(None);
            }
        }
    }
    edges.sort_unstable();
    edges.dedup();
    Ok(Some(edges))
}
pub async fn list(s: Session, Json(req): Json<Query>) -> Response {
    if !crate::user(&s).await.is_some_and(|u| u.admin()) {
        return Code::FORBIDDEN.into_response();
    }
    let site = crate::site();
    if req.version != site.version {
        return Code::CONFLICT.into_response();
    }
    if site.by_id(req.id).is_none() {
        return Code::NOT_FOUND.into_response();
    }
    let edges = match site.lookup.sources.get_or_try_init(|| build(&site)).await {
        Ok(Some(v)) => v,
        Ok(None) => return Code::PAYLOAD_TOO_LARGE.into_response(),
        Err(code) => return code.into_response(),
    };
    let range =
        &edges[edges.partition_point(|p| p.0 < req.id)..edges.partition_point(|p| p.0 <= req.id)];
    let rows = range
        .iter()
        .skip(req.offset)
        .take(100)
        .map(|p| &p.1)
        .collect::<Vec<_>>();
    (
        [("cache-control", "no-store")],
        Json(json!({"version":site.version,"rows":rows,"total":range.len()})),
    )
        .into_response()
}
