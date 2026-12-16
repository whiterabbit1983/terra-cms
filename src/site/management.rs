//! Session-based resource and single-element endpoints with revision checks.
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
    allocate: bool,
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
    let mut result = json!({"version":site.version,"pages":entries,"next":next});
    if filter.allocate {
        if !u.editor() {
            return StatusCode::FORBIDDEN.into_response();
        }
        let next_id = site
            .pages
            .iter()
            .map(|p| p.id)
            .max()
            .unwrap_or_default()
            .checked_add(1);
        result["next_id"] = json!(next_id);
    }
    reply(result)
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Branch {
    parent: u32,
    offset: usize,
    version: Option<u64>,
    q: String,
    limit: Option<usize>,
}

#[derive(Default)]
pub(super) struct BranchIndex {
    pub(super) visible: Vec<usize>,
    children: std::collections::HashMap<u32, Vec<usize>>,
}
impl Site {
    pub(super) fn branch_index(&self, role: &str) -> std::sync::Arc<BranchIndex> {
        let cache = &self.lookup.branches;
        if let Some(index) = cache.lock().unwrap().get(role) {
            return index.clone();
        }
        let mut index = BranchIndex::default();
        for (i, p) in self.pages.iter().enumerate() {
            if !p.deleted && self.readable(role, p) {
                index.visible.push(i)
            }
        }
        let allowed: std::collections::HashSet<_> =
            index.visible.iter().map(|&i| self.pages[i].id).collect();
        for &i in &index.visible {
            let parent = self.pages[i].parent;
            let root = if allowed.contains(&parent) { parent } else { 0 };
            index.children.entry(root).or_default().push(i);
        }
        let mut cache = cache.lock().unwrap();
        if cache.len() >= 8 {
            cache.clear()
        }
        cache
            .entry(role.to_owned())
            .or_insert_with(|| std::sync::Arc::new(index))
            .clone()
    }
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
    let limit = filter.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let index = site.branch_index(&u.role);
    let slice = if q.is_empty() {
        index
            .children
            .get(&filter.parent)
            .map(Vec::as_slice)
            .unwrap_or_default()
    } else {
        &index.visible
    };
    let mut entries = Vec::new();
    let mut total = if q.is_empty() {
        filter.offset.min(slice.len())
    } else {
        0
    };
    for &pos in &slice[total..] {
        let p = &site.pages[pos];
        if !q.is_empty() && !p.title.to_lowercase().contains(&q) && q != format!("#{}", p.id) {
            continue;
        }
        if total >= filter.offset && entries.len() < limit {
            entries.push(
                json!({"id":p.id,"title":p.title,"children":index.children.contains_key(&p.id)}),
            );
        }
        total += 1;
        if q.is_empty() && entries.len() == limit {
            break;
        }
    }
    if q.is_empty() {
        total = slice.len()
    }
    let end = filter.offset.saturating_add(limit);
    let next = (end < total).then_some(end);
    reply(json!({"version":site.version,"pages":entries,"next":next,"total":total}))
}

async fn tree_actions(s: Session, Path(id): Path<u32>) -> Response {
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let site = site();
    let Some(p) = site
        .by_id(id)
        .filter(|p| !p.deleted && site.readable(&u.role, p))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let grant = |action: &str| u.admin() || u.role == "editor" || site.policy(&u.role, action);
    let edit = u.editor() && u.allows("direct") && site.can_draft(&u.role, id);
    let create =
        edit && grant("create") && !site.denied(&u.role, p, "create") && site.can_add_child(p);
    let trash = edit
        && id != 1
        && grant("trash")
        && !site.denied(&u.role, p, "trash")
        && !(p.published && super::editorial::needs_review(&u.role))
        && !super::team::blocked(id, &u.name)
        && !site.pages.iter().any(|q| q.parent == id && !q.deleted);
    reply(json!({"version":site.version,"create":create,"trash":trash}))
}

async fn detail(s: Session, Path(id): Path<u32>) -> Response {
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let site = site();
    match site.by_id(id).filter(|p| site.readable(&u.role, p)) {
        Some(page) => {
            let mut page = page.clone();
            if let Some(key) = site.deferred.get(&id) {
                let Ok(body) = crate::db().document_body(key).await else {
                    return StatusCode::SERVICE_UNAVAILABLE.into_response();
                };
                page.content = body;
            }
            reply(
                json!({"version":site.version,"page":page,"editable":u.editor()&&site.can_draft(&u.role,id)}),
            )
        }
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
            Operation::Tv { ids, .. } => ids.iter().all(|id| self.can_draft(role, *id)),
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

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Element {
    Suggest {
        prefix: String,
    },
    History {
        key: String,
        before: Option<i64>,
    },
    Revision {
        key: String,
        version: i64,
    },
    List {
        offset: usize,
        query: String,
    },
    Read {
        key: String,
    },
    Save {
        key: String,
        version: u64,
        source: String,
    },
}

async fn element(s: Session, Json(cmd): Json<Element>) -> Response {
    let _guard = if matches!(cmd, Element::Save { .. }) {
        Some(crate::SAVE.lock().await)
    } else {
        None
    };
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(old) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let allowed = |key: &str| {
        !old.element_files.contains_key(key) && (u.admin() || old.mode(key, &u.role) != "deny")
    };
    let maps = [
        ("templates", &old.templates),
        ("chunks", &old.chunks),
        ("snippets", &old.snippets),
        ("plugins", &old.plugins),
        ("settings", &old.settings),
    ];
    if let Element::Suggest { prefix } = cmd {
        if prefix.len() > 128 {
            return StatusCode::BAD_REQUEST.into_response();
        }
        let term = prefix.to_ascii_lowercase();
        let static_tags = [
            "*pagetitle",
            "*content",
            "*url",
            "*id",
            "*lang",
            "Menu",
            "Blocks",
            "Breadcrumbs",
            "Seo",
            "Resources",
            "Search",
            "Account",
            "Languages",
            "Rows",
            "Catalog",
            "Alternates",
            "Comments",
        ];
        let tags: Vec<_> = static_tags
            .into_iter()
            .map(str::to_owned)
            .chain(old.variables.keys().map(|name| format!("*{name}")))
            .chain(
                old.chunks
                    .keys()
                    .filter(|n| allowed(&format!("chunks:{n}")))
                    .map(|name| format!("${name}")),
            )
            .chain(
                old.settings
                    .keys()
                    .filter(|n| allowed(&format!("settings:{n}")))
                    .map(|name| format!("++{name}")),
            )
            .chain(
                old.snippets
                    .keys()
                    .filter(|n| allowed(&format!("snippets:{n}")))
                    .cloned(),
            )
            .filter(|s| s.to_ascii_lowercase().starts_with(&term))
            .take(32)
            .collect();
        return reply(json!(tags));
    }
    if let Element::List { offset, query } = cmd {
        if query.len() > 256 {
            return StatusCode::BAD_REQUEST.into_response();
        }
        let term = query.to_lowercase();
        let mut keys: Vec<_> = maps
            .iter()
            .flat_map(|(kind, map)| map.keys().map(move |name| format!("{kind}:{name}")))
            .filter(|key| allowed(key) && key.to_lowercase().contains(&term))
            .skip(offset)
            .take(51)
            .collect();
        let more = keys.len() > 50;
        keys.truncate(50);
        return reply(json!({"version":old.version,"keys":keys,"more":more}));
    }
    let key = match &cmd {
        Element::History { key, .. }
        | Element::Revision { key, .. }
        | Element::Read { key }
        | Element::Save { key, .. } => key,
        _ => unreachable!(),
    };
    let Some((kind, name)) = key.split_once(':') else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(source) = maps
        .iter()
        .find(|(k, _)| *k == kind)
        .and_then(|(_, m)| m.get(name))
        .filter(|_| allowed(key))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if matches!(cmd, Element::History { .. } | Element::Revision { .. }) {
        if !u.admin() || kind == "settings" {
            return StatusCode::NOT_FOUND.into_response();
        }
        let pool = &crate::db().0;
        if let Element::Revision { version, .. } = cmd {
            return match sqlx::query_scalar::<_,String>("SELECT source FROM element_versions WHERE reference=$1 AND version=$2 AND removed=0 AND version>COALESCE((SELECT MAX(version) FROM element_versions WHERE reference=$1 AND removed=1),-1)").bind(key).bind(version).fetch_optional(pool).await{
                Ok(Some(source))=>reply(json!({"source":source,"version":version})),
                Ok(None)=>StatusCode::NOT_FOUND.into_response(),
                Err(_)=>StatusCode::SERVICE_UNAVAILABLE.into_response()
            };
        }
        if let Element::History { before, .. } = cmd {
            return match sqlx::query_as::<_,(i64,String,String)>("SELECT version,created,author FROM element_versions WHERE reference=$1 AND version<$2 AND version>COALESCE((SELECT MAX(version) FROM element_versions WHERE reference=$1 AND removed=1),-1) ORDER BY version DESC LIMIT 25").bind(key).bind(before.unwrap_or(i64::MAX)).fetch_all(pool).await{
                Ok(rows)=>reply(json!(rows.into_iter().map(|(version,created,author)|json!({"version":version,"created":created,"author":author})).collect::<Vec<_>>())),
                Err(_)=>StatusCode::SERVICE_UNAVAILABLE.into_response()
            };
        }
    }
    let editable = u.admin() || u.editor() && old.mode(key, &u.role) == "edit";
    if let Element::Save {
        version,
        source: ref value,
        ..
    } = cmd
    {
        if !editable {
            return StatusCode::FORBIDDEN.into_response();
        }
        if version != old.version {
            return StatusCode::CONFLICT.into_response();
        }
        let mut next = (*old).clone();
        let target = match kind {
            "templates" => &mut next.templates,
            "chunks" => &mut next.chunks,
            "plugins" => &mut next.plugins,
            "snippets" => &mut next.snippets,
            _ => &mut next.settings,
        };
        target.insert(name.into(), value.clone());
        return crate::commit(&u, &old, next, false).await;
    }
    reply(
        json!({"key":key,"source":source,"history":u.admin()&&kind!="settings","editable":editable,"version":old.version}),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Patch {
    version: u64,
    changes: Vec<Change>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    key: String,
    source: String,
}

// Only operate on a server-owned copy. Never deserialize configuration into
// a default Site: missing maps are not requests to reset their contents.
async fn patch(s: Session, Json(input): Json<Patch>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !u.admin() {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(old) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if old.version != input.version {
        return StatusCode::CONFLICT.into_response();
    }
    if !(1..=64).contains(&input.changes.len()) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let mut next = (*old).clone();
    let mut seen = std::collections::HashSet::new();
    for change in input.changes {
        if old.element_files.contains_key(&change.key) {
            return StatusCode::CONFLICT.into_response();
        }
        let Some((kind, name)) = change.key.split_once(':') else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        if !seen.insert(change.key.clone()) {
            return StatusCode::BAD_REQUEST.into_response();
        }
        let map = match kind {
            "templates" => &mut next.templates,
            "chunks" => &mut next.chunks,
            "plugins" => &mut next.plugins,
            "snippets" => &mut next.snippets,
            "settings" => &mut next.settings,
            _ => return StatusCode::BAD_REQUEST.into_response(),
        };
        if kind != "settings" && !map.contains_key(name) {
            return StatusCode::NOT_FOUND.into_response();
        }
        map.insert(name.into(), change.source);
    }
    crate::commit(&u, &old, next, false).await
}

pub fn routes(r: &mut Router) {
    r.post("/admin/v1/config", patch)
        .middleware(laravel::http::middleware::LimitBody::megabytes(2));
    r.post("/admin/v1/elements", element);
    r.get("/admin/v1/session", session);
    r.post("/admin/v1/login", crate::login);
    r.post("/admin/v1/logout", crate::logout);
    r.get("/admin/v1/pages", list);
    r.get("/admin/v1/tree", tree);
    r.get("/admin/v1/pages/{id}", detail);
    r.get("/admin/v1/tree-actions/{id}", tree_actions);
    r.post("/admin/v1/pages", write);
}
