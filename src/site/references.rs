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
    let inline = inline_links(text).map(|(_, path)| path);
    let html = ["href=\"", "href='"].into_iter().flat_map(|prefix| {
        text.split(prefix)
            .skip(1)
            .filter_map(|s| s.split(['\'', '"', '?', '#']).next())
    });
    let tags = text
        .split("[[~")
        .skip(1)
        .filter_map(|s| s.split_once("]]")?.0.parse::<u32>().ok());
    for id in inline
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
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Index {
    edges: Vec<(u32, String)>,
    bytes: usize,
}

impl Site {
    // Re-resolution is necessary when a previously missing path becomes live.
    // Patch only stable route sets and fully available changed sources.
    pub(crate) fn update_sources(&self, old: &Self) {
        let Some(Some(index)) = old.lookup.sources.get() else {
            return;
        };
        if self.templates != old.templates
            || self.chunks != old.chunks
            || self.element_files != old.element_files
            || self.pages.len() != old.pages.len()
        {
            return;
        }
        let mut changed = std::collections::HashSet::new();
        let mut budget = 64_000_000usize.saturating_sub(index.bytes);
        let mut additions = Vec::new();
        for (p, q) in self.pages.iter().zip(&old.pages) {
            if p.id != q.id
                || p.slug != q.slug
                || p.parent != q.parent
                || p.domain != q.domain
                || p.format != q.format
                || p.suffix != q.suffix
            {
                return;
            }
            if p.deleted == q.deleted
                && self.deferred.get(&p.id) == old.deferred.get(&p.id)
                && p.content == q.content
            {
                continue;
            }
            if old.deferred.contains_key(&q.id)
                || self.deferred.contains_key(&p.id)
                || changed.len() >= 256
            {
                return;
            }
            if !q.deleted {
                budget += q.content.len()
            }
            let key = format!("page:{}", p.id);
            if !p.deleted && !scan(self, &mut additions, &mut budget, &key, &p.content) {
                return;
            }
            changed.insert(key);
        }
        let mut edges: Vec<_> = index
            .edges
            .iter()
            .filter(|(_, key)| !changed.contains(key))
            .cloned()
            .collect();
        if edges.len() + additions.len() > 500_000 {
            return;
        }
        additions.sort_unstable();
        additions.dedup();
        edges.extend(additions);
        edges.sort_unstable();
        let _ = self.lookup.sources.set(Some(Index {
            edges,
            bytes: 64_000_000 - budget,
        }));
    }
}

async fn build(site: &Site) -> Result<Option<Index>, Code> {
    if let Some(index) = super::search::recover::<Index>(site.version, 3).await
        && index.edges.len() <= 500_000
        && index.bytes <= 64_000_000
        && index.edges.is_sorted()
    {
        let _ = site.lookup.sources_saved.set(());
        return Ok(Some(index));
    }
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
    Ok(Some(Index {
        edges,
        bytes: 64_000_000 - budget,
    }))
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
    site.lookup
        .sources_saved
        .get_or_init(|| async {
            if !crate::replica::enabled() {
                super::search::persist(site.version, 3, edges).await
            }
        })
        .await;
    let edges = &edges.edges;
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
