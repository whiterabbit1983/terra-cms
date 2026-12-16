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
    tv: String,
    value: String,
    q: String,
    body: bool,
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
#[derive(Default)]
pub(super) struct TvIndex(
    std::collections::HashMap<String, std::collections::HashMap<String, Vec<usize>>>,
);
impl Filter {
    pub(super) fn rows<'a>(
        &self,
        site: &Site,
        visible: &'a [usize],
        window: Option<(usize, usize)>,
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
        if !self.tv.is_empty() {
            if self.value.len() > 4096 || !site.variables.contains_key(&self.tv) {
                return Err(Code::BAD_REQUEST);
            }
            let mut cache = site.lookup.tv_index.lock().unwrap();
            if cache.0.len() >= 4 && !cache.0.contains_key(&self.tv) {
                cache.0.clear()
            }
            if !cache.0.contains_key(&self.tv) {
                let mut index = std::collections::HashMap::<String, Vec<usize>>::new();
                let mut bytes = 0;
                for (i, p) in site.pages.iter().enumerate() {
                    if let Some(value) = p.fields.get(&self.tv).filter(|v| v.len() <= 4096) {
                        bytes += value.len() + 64;
                        if bytes > 32_000_000 {
                            break;
                        }
                        index.entry(value.clone()).or_default().push(i);
                    }
                }
                if bytes <= 32_000_000 {
                    cache.0.insert(self.tv.clone(), index);
                }
            }
            if let Some(index) = cache.0.get(&self.tv) {
                if let Some(matches) = index.get(&self.value) {
                    if matches.len() < rows.len() {
                        rows = Cow::Owned(
                            matches
                                .iter()
                                .copied()
                                .filter(|i| rows.binary_search(i).is_ok())
                                .collect(),
                        )
                    } else {
                        rows.to_mut().retain(|i| matches.binary_search(i).is_ok())
                    }
                } else {
                    rows = Cow::Owned(Vec::new())
                }
            } else {
                drop(cache);
                rows.to_mut()
                    .retain(|i| site.pages[*i].fields.get(&self.tv) == Some(&self.value))
            }
        } else if !self.value.is_empty() {
            return Err(Code::BAD_REQUEST);
        }
        if self.q.len() > 256 {
            return Err(Code::BAD_REQUEST);
        }
        let q = self.q.trim().to_lowercase();
        if let Some(id) = q.strip_prefix('#') {
            let id = id.parse::<u32>().map_err(|_| Code::BAD_REQUEST)?;
            rows.to_mut().retain(|i| site.pages[*i].id == id)
        } else if !q.is_empty() {
            let labels = site.lookup.labels.get_or_init(|| {
                let mut left = 32_000_000usize;
                site.pages
                    .iter()
                    .map(|p| {
                        let label = format!("{} {}", p.title, p.slug).to_lowercase();
                        left = left.checked_sub(label.len() + 24)?;
                        Some(label)
                    })
                    .collect::<Option<Vec<_>>>()
            });
            rows.to_mut().retain(|i| {
                let p = &site.pages[*i];
                labels.as_ref().map_or_else(
                    || {
                        format!("{} {}", p.title, p.slug)
                            .to_lowercase()
                            .contains(&q)
                    },
                    |list| list[*i].contains(&q),
                ) || (self.body && p.content.to_lowercase().contains(&q))
            })
        }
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
            let compare = |a: &usize, b: &usize| {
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
            };
            let (start, n) = window.unwrap_or((0, rows.len()));
            if start < rows.len() {
                // Selection can do more work than a linear pass on ordered runs.
                if rows.is_sorted_by(|a, b| compare(a, b).is_le()) {
                    return Ok(rows);
                }
                let all = rows.to_mut();
                if all.is_sorted_by(|a, b| compare(a, b).is_ge()) {
                    all.reverse();
                    return Ok(rows);
                }
                if start > 0 {
                    all.select_nth_unstable_by(start, compare);
                }
                let tail = &mut all[start..];
                if n < tail.len() {
                    tail.select_nth_unstable_by(n, compare);
                }
                let len = n.min(tail.len());
                tail[..len].sort_unstable_by(compare);
            }
        }
        Ok(rows)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    version: u64,
    id: u32,
    patch: Patch,
}
#[derive(Deserialize)]
#[serde(tag = "section", rename_all = "snake_case", deny_unknown_fields)]
enum Patch {
    Document {
        title: String,
        content: String,
        slug: String,
        parent: u32,
        template: String,
        menu: bool,
        published: bool,
        start: u64,
        end: u64,
    },
    Tv {
        name: String,
        #[serde(deserialize_with = "Deserialize::deserialize")]
        value: Option<String>,
    },
    Seo {
        title: String,
        description: String,
        menutitle: String,
        longtitle: String,
        introtext: String,
        summary: String,
        noindex: bool,
        hide_search: bool,
        hide_list: bool,
        container: bool,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    version: u64,
    id: u32,
    title: String,
    content: String,
    blocks: Option<(String, String)>,
}
pub async fn preview(s: Session, Json(req): Json<Preview>) -> Response {
    let Some(u) = crate::user(&s).await else {
        return Code::UNAUTHORIZED.into_response();
    };
    let Ok(site) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if req.version != site.version {
        return Code::CONFLICT.into_response();
    }
    let Some(page) = site
        .by_id(req.id)
        .filter(|p| !p.deleted && site.readable(&u.role, p))
    else {
        return Code::NOT_FOUND.into_response();
    };
    let html = if u.admin()
        && matches!(page.resource, super::Resource::Document)
        && matches!(
            page.format,
            super::routes::Format::Default | super::routes::Format::Html
        ) {
        let mut draft = (*site).clone();
        let p = draft.pages.iter_mut().find(|p| p.id == req.id).unwrap();
        p.title = req.title;
        p.content = req.content.into();
        if let Some((key, value)) = req.blocks {
            if !site.variables.get(&key).is_some_and(|tv| {
                tv.kind == "blocks"
                    && (tv.template.is_empty() || tv.template == p.template)
                    && site.resolved_rows(&key, tv, &value).is_some()
            }) {
                return Code::UNPROCESSABLE_ENTITY.into_response();
            }
            p.fields.insert(key, value);
        }
        if let Err(msg) = draft.validate_change(&site) {
            return (Code::UNPROCESSABLE_ENTITY, msg).into_response();
        }
        match draft.output(draft.by_id(req.id).unwrap(), true).await {
            Ok(super::Output::Html { body, .. }) => body,
            _ => return Code::UNPROCESSABLE_ENTITY.into_response(),
        }
    } else {
        super::markdown(&req.content)
    };
    (
        [("cache-control", "private, no-store")],
        Json(json!({"html":html})),
    )
        .into_response()
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Composition {
    library: Option<String>,
    version: u64,
    id: u32,
    field: String,
}
pub(super) type References = Vec<(u32, u32, &'static str)>;
fn references(site: &Site) -> Option<References> {
    let mut edges = Vec::new();
    for p in &site.pages {
        if p.deleted {
            continue;
        }
        if p.parent != 0 {
            edges.push((p.parent, p.id, "parent"))
        }
        if let super::Resource::Symlink(key) | super::Resource::Weblink(key) = &p.resource
            && let Ok(id) = key.parse()
        {
            edges.push((id, p.id, "target"))
        }
        for (name, value) in &p.fields {
            if site.variables.get(name).is_some_and(|tv| {
                tv.kind == "resource" && (tv.template.is_empty() || tv.template == p.template)
            }) && let Ok(id) = value.parse()
            {
                edges.push((id, p.id, "tv"))
            }
        }
        if edges.len() > 2_000_000 {
            return None;
        }
    }
    edges.sort_unstable();
    edges.dedup();
    Some(edges)
}
#[derive(Deserialize)]
pub struct ReferenceQuery {
    version: u64,
    id: u32,
    #[serde(default)]
    offset: usize,
}
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Trash {
    version: u64,
    q: String,
    parent: Option<u32>,
    offset: usize,
}
pub async fn trash(s: Session, Json(req): Json<Trash>) -> Response {
    if !crate::user(&s).await.is_some_and(|u| u.admin()) {
        return Code::FORBIDDEN.into_response();
    }
    let site = crate::site();
    if req.version != site.version {
        return Code::CONFLICT.into_response();
    }
    if req.q.len() > 256 {
        return Code::BAD_REQUEST.into_response();
    }
    let q = req.q.trim().to_lowercase();
    let mut total = 0usize;
    let mut rows = Vec::new();
    for p in site
        .pages
        .iter()
        .filter(|p| p.deleted && req.parent.is_none_or(|id| p.parent == id))
    {
        if !q.is_empty()
            && !p.title.to_lowercase().contains(&q)
            && !p.slug.to_lowercase().contains(&q)
            && q != format!("#{}", p.id)
        {
            continue;
        }
        if total >= req.offset && rows.len() < 25 {
            rows.push(json!({"id":p.id,"title":p.title,"parent":p.parent,"slug":p.slug,"published":p.published}))
        }
        total += 1;
    }
    (
        [("cache-control", "no-store")],
        Json(json!({"rows":rows,"total":total,"version":site.version})),
    )
        .into_response()
}
pub async fn descendants(s: Session, Json(req): Json<ReferenceQuery>) -> Response {
    if !crate::user(&s).await.is_some_and(|u| u.admin()) {
        return Code::FORBIDDEN.into_response();
    }
    let site = crate::site();
    if site.version != req.version {
        return Code::CONFLICT.into_response();
    }
    if site.by_id(req.id).is_none() {
        return Code::NOT_FOUND.into_response();
    }
    let Ok(offset) = i64::try_from(req.offset) else {
        return Code::BAD_REQUEST.into_response();
    };
    let Ok(rows)=sqlx::query_as::<_,(i64,i64)>("WITH RECURSIVE branch(id) AS (SELECT id FROM tree_parents WHERE parent=$1 UNION SELECT p.id FROM tree_parents p JOIN branch b ON p.parent=b.id) SELECT version,COALESCE(id,0) FROM (SELECT MAX(version) AS version FROM site_commits) head LEFT JOIN (SELECT id FROM branch ORDER BY id LIMIT 101 OFFSET $2) page ON 1=1 ORDER BY id").bind(i64::from(req.id)).bind(offset).fetch_all(&crate::db().0).await else{return Code::SERVICE_UNAVAILABLE.into_response()};
    if rows.first().is_none_or(|r| r.0 != req.version as i64)
        || crate::site().version != req.version
    {
        return Code::CONFLICT.into_response();
    }
    ([("cache-control","no-store")],Json(json!({"version":req.version,"ids":rows.iter().take(100).filter(|r|r.1!=0).map(|p|p.1).collect::<Vec<_>>(),"more":rows.len()>100}))).into_response()
}
pub async fn incoming(s: Session, Json(req): Json<ReferenceQuery>) -> Response {
    if !crate::user(&s).await.is_some_and(|u| u.admin()) {
        return Code::FORBIDDEN.into_response();
    }
    let site = crate::site();
    if site.version != req.version {
        return Code::CONFLICT.into_response();
    }
    if site.by_id(req.id).is_none() {
        return Code::NOT_FOUND.into_response();
    }
    let Some(edges) = site.lookup.references.get_or_init(|| references(&site)) else {
        return Code::PAYLOAD_TOO_LARGE.into_response();
    };
    let range =
        &edges[edges.partition_point(|e| e.0 < req.id)..edges.partition_point(|e| e.0 <= req.id)];
    let rows = range
        .iter()
        .skip(req.offset)
        .take(100)
        .map(|(_, id, kind)| (id, kind))
        .collect::<Vec<_>>();
    (
        [("cache-control", "no-store")],
        Json(json!({"version":site.version,"rows":rows,"total":range.len()})),
    )
        .into_response()
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shared {
    version: u64,
    name: String,
    field: String,
    data: String,
    approval: Option<String>,
}
pub async fn shared(s: Session, Json(req): Json<Shared>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(user) = crate::user(&s)
        .await
        .filter(|u| u.admin() && u.allows("direct"))
    else {
        return Code::FORBIDDEN.into_response();
    };
    let origin = crate::site();
    if req.version != origin.version {
        return Code::CONFLICT.into_response();
    }
    if !origin
        .block_library
        .get(&req.name)
        .is_some_and(|set| set.field == req.field)
    {
        return Code::NOT_FOUND.into_response();
    }
    if req.data.len() > 256000 {
        return Code::PAYLOAD_TOO_LARGE.into_response();
    }
    let Ok(old) = crate::db().materialize(origin).await else {
        return Code::SERVICE_UNAVAILABLE.into_response();
    };
    let mut next = (*old).clone();
    let set = next.block_library.get_mut(&req.name).unwrap();
    if set.data == req.data {
        return Code::UNPROCESSABLE_ENTITY.into_response();
    }
    set.data = req.data;
    let token = crate::store::digest(
        &serde_json::to_string(&("shared-v1", req.version, &req.name, &req.field, &set.data))
            .unwrap(),
    );
    if let Some(approval) = req.approval {
        if token != approval {
            return Code::CONFLICT.into_response();
        }
        return crate::commit(&user, &old, next, false).await;
    }
    if let Err(e) = crate::prepare_commit(&user, &old, &mut next).await {
        return e;
    }
    let count = old
        .pages
        .iter()
        .filter_map(|p| p.fields.get(&req.field))
        .filter(|value| {
            serde_json::from_str::<Vec<super::Fields>>(value).is_ok_and(|rows| {
                rows.iter().any(|r| {
                    r.get("type").is_some_and(|k| k == "@shared")
                        && r.get("name") == Some(&req.name)
                })
            })
        })
        .count();
    (
        [("cache-control", "no-store")],
        Json(json!({"approval":token,"direct":count})),
    )
        .into_response()
}
pub async fn composition(s: Session, Json(req): Json<Composition>) -> Response {
    let Some(u) = crate::user(&s)
        .await
        .filter(|u| u.editor() && u.allows("direct"))
    else {
        return Code::FORBIDDEN.into_response();
    };
    let site = crate::site();
    if req.version != site.version {
        return Code::CONFLICT.into_response();
    }
    let Some(page) = site
        .by_id(req.id)
        .filter(|p| site.readable(&u.role, p) && site.can_draft(&u.role, p.id))
    else {
        return Code::NOT_FOUND.into_response();
    };
    let Some(tv) = site.variables.get(&req.field).filter(|tv| {
        tv.kind == "blocks"
            && (tv.template.is_empty() || tv.template == page.template)
            && (u.admin() || site.mode(&format!("variables:{}", req.field), &u.role) != "deny")
    }) else {
        return Code::NOT_FOUND.into_response();
    };
    if let Some(name) = req.library {
        let Some(set) = site
            .block_library
            .get(&name)
            .filter(|s| s.field == req.field)
        else {
            return Code::NOT_FOUND.into_response();
        };
        return (
            [("cache-control", "no-store")],
            Json(json!({"version":site.version,"rows":tv.rows(&set.data)})),
        )
            .into_response();
    }
    let names: Vec<_> = site
        .block_library
        .iter()
        .filter(|(_, set)| set.field == req.field)
        .map(|(key, _)| key)
        .collect();
    let value = page
        .fields
        .get(&req.field)
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("[]");
    let Some(expanded) = site.resolved_rows(&req.field, tv, value) else {
        return Code::UNPROCESSABLE_ENTITY.into_response();
    };
    let rows = serde_json::from_str::<Vec<super::Fields>>(value).unwrap_or_default();
    (
        [("cache-control", "no-store")],
        Json(json!({"rows":rows,"expanded":expanded.len(),"library":names,"version":site.version})),
    )
        .into_response()
}
pub async fn blocks(s: Session, axum::extract::Path(id): axum::extract::Path<u32>) -> Response {
    let Some(u) = crate::user(&s)
        .await
        .filter(|u| u.editor() && u.allows("direct"))
    else {
        return Code::FORBIDDEN.into_response();
    };
    let site = crate::site();
    let Some(page) = site
        .by_id(id)
        .filter(|p| site.readable(&u.role, p) && site.can_draft(&u.role, id))
    else {
        return Code::NOT_FOUND.into_response();
    };
    let mut fields = std::collections::BTreeMap::new();
    for (key, tv) in &site.variables {
        if tv.kind != "blocks"
            || !tv.template.is_empty() && tv.template != page.template
            || !u.admin() && site.mode(&format!("variables:{key}"), &u.role) == "deny"
        {
            continue;
        }
        let kinds: Vec<_> = tv
            .sections()
            .unwrap_or_default()
            .into_iter()
            .filter(|(name, _)| {
                u.admin() || site.mode(&format!("chunks:{name}"), &u.role) != "deny"
            })
            .map(|(name, columns)| json!({"name":name,"keys":columns.keys().collect::<Vec<_>>()}))
            .collect();
        fields.insert(key, kinds);
    }
    (
        [("cache-control", "no-store")],
        Json(json!({"version":site.version,"fields":fields})),
    )
        .into_response()
}
pub async fn save(s: Session, Json(req): Json<Edit>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(u) = crate::user(&s)
        .await
        .filter(|u| u.editor() && u.allows("direct"))
    else {
        return Code::FORBIDDEN.into_response();
    };
    let old = crate::site();
    if old.version != req.version {
        return Code::CONFLICT.into_response();
    }
    let Some(current) = old
        .by_id(req.id)
        .filter(|p| old.readable(&u.role, p) && old.can_draft(&u.role, p.id))
    else {
        return Code::NOT_FOUND.into_response();
    };
    let loaded = if crate::packages::needs_snapshot() {
        crate::db().materialize(old.clone()).await
    } else {
        old.with_source(current.id).await
    };
    let Ok(old) = loaded else {
        return Code::SERVICE_UNAVAILABLE.into_response();
    };
    let current = old.by_id(req.id).unwrap();
    let mut page = current.clone();
    match req.patch {
        Patch::Document {
            title,
            content,
            slug,
            parent,
            template,
            menu,
            published,
            start,
            end,
        } => {
            if current.parent != parent
                && !old
                    .by_id(parent)
                    .is_some_and(|p| !p.deleted && old.readable(&u.role, p))
            {
                return Code::FORBIDDEN.into_response();
            }
            page.title = title;
            page.content = content.into();
            page.slug = slug;
            page.parent = parent;
            page.template = template;
            page.menu = menu;
            page.published = published;
            page.start = start;
            page.end = end;
        }
        Patch::Tv { name, value } => {
            if !old
                .variables
                .get(&name)
                .is_some_and(|tv| tv.template.is_empty() || tv.template == page.template)
                || value.as_ref().is_some_and(|s| s.len() > 2_000_000)
            {
                return Code::UNPROCESSABLE_ENTITY.into_response();
            }
            if let Some(value) = value {
                page.fields.insert(name, value);
            } else {
                page.fields.remove(&name);
            }
        }
        Patch::Seo {
            title,
            description,
            menutitle,
            longtitle,
            introtext,
            summary,
            noindex,
            hide_search,
            hide_list,
            container,
        } => {
            page.seo.title = title;
            page.seo.description = description;
            page.seo.menutitle = menutitle;
            page.seo.longtitle = longtitle;
            page.seo.introtext = introtext;
            page.seo.summary = summary;
            page.seo.noindex = noindex;
            page.seo.hide_search = hide_search;
            page.seo.hide_list = hide_list;
            page.seo.container = container;
        }
    }
    // This handler holds SAVE and has authenticated direct edit and page
    // access. Reuse delegated policy and form checks on the two snapshots;
    // all deferred sources outside the edited page are identical.
    if let Some(mut next) = old.replace_text(&page) {
        if !u.admin() {
            // replace_text reconstructs a single page and proves every other
            // field unchanged. No order, ancestry, group or configuration delta.
            let permitted = (u.role == "editor" || old.policy(&u.role, "edit"))
                && old.can_draft(&u.role, page.id)
                && next.can_draft(&u.role, page.id);
            debug_assert_eq!(permitted, old.permits(&next, &u.role));
            if !permitted {
                return Code::FORBIDDEN.into_response();
            }
            let checked = old.check_form_rows(&next, &u.role, std::iter::once(&page));
            debug_assert_eq!(checked, old.check_forms(&next, &u.role));
            if let Err(message) = checked {
                return (Code::UNPROCESSABLE_ENTITY, message).into_response();
            }
        }
        if super::team::blocked(page.id, &u.name) {
            return Code::LOCKED.into_response();
        }
        if super::editorial::needs_review(&u.role) && page.published {
            return Code::FORBIDDEN.into_response();
        }
        if let Err(msg) = next.bindings(None).await {
            return (Code::UNPROCESSABLE_ENTITY, msg).into_response();
        }
        next.version += 1;
        if let Err(msg) = crate::packages::validate("update", json!([page.id]).to_string())
            .and_then(|_| {
                if next.deferred.is_empty() {
                    crate::packages::validate_lazy("save", || serde_json::to_string(&next).unwrap())
                } else if crate::packages::needs_snapshot() {
                    Err("Повторите сохранение после обновления расширений")
                } else {
                    Ok(())
                }
            })
        {
            return (Code::UNPROCESSABLE_ENTITY, msg).into_response();
        }
        if crate::db()
            .save_local(
                &mut next,
                &page,
                &u.name,
                if page.seo != current.seo {
                    "resource.seo"
                } else {
                    "resource.update"
                },
            )
            .await
            .is_err()
        {
            crate::diagnostics::report("storage", page.id, old.version, "Не удалось записать сайт")
                .await;
            return Code::INTERNAL_SERVER_ERROR.into_response();
        }
        let version = next.version;
        if page.content.len() >= 4096
            && !page.content.contains('\0')
            && next.can_defer()
            && std::env::var("TERRA_LAZY_WRITER").as_deref() == Ok("1")
        {
            std::sync::Arc::make_mut(&mut next.deferred)
                .insert(page.id, crate::store::digest(&page.content));
            next.indexed_mut(page.id).content = Default::default();
        }
        *crate::SITE.get().unwrap().write().unwrap() = std::sync::Arc::new(next);
        super::search::schedule();
        return Json(version).into_response();
    }
    let Ok(old) = crate::db().materialize(old).await else {
        return Code::SERVICE_UNAVAILABLE.into_response();
    };
    let mut next = (*old).clone();
    if let Err(msg) = next.apply_resources(super::resources::Operation::Save {
        page: Box::new(page),
        allow_rebase: false,
    }) {
        return (Code::UNPROCESSABLE_ENTITY, msg).into_response();
    }
    crate::commit(&u, &old, next, false).await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    slot: u8,
    filter: Option<Filter>,
    #[serde(default)]
    clear: bool,
}
pub async fn views(s: Session, Json(req): Json<View>) -> Response {
    let _accounts = crate::recovery::LOCK.lock().await;
    let Some(u) = crate::user(&s).await else {
        return Code::UNAUTHORIZED.into_response();
    };
    if !(1..=5).contains(&req.slot) || req.clear && req.filter.is_some() {
        return Code::BAD_REQUEST.into_response();
    }
    let attr = format!("table{}", req.slot);
    let pool = &crate::db().0;
    let done = if let Some(filter) = req.filter {
        let data = serde_json::to_string(&filter).unwrap();
        let site = crate::site();
        if data.len() > 8192 || filter.rows(&site, &[], None).is_err() {
            return Code::BAD_REQUEST.into_response();
        }
        sqlx::query("INSERT INTO manager_preferences(owner,attribute,choice) VALUES($1,$2,$3) ON CONFLICT(owner,attribute) DO UPDATE SET choice=excluded.choice").bind(u.name).bind(attr).bind(data).execute(pool).await
    } else if req.clear {
        sqlx::query("DELETE FROM manager_preferences WHERE owner=$1 AND attribute=$2")
            .bind(u.name)
            .bind(attr)
            .execute(pool)
            .await
    } else {
        return match sqlx::query_scalar::<_, String>(
            "SELECT choice FROM manager_preferences WHERE owner=$1 AND attribute=$2",
        )
        .bind(u.name)
        .bind(attr)
        .fetch_optional(pool)
        .await
        {
            Ok(Some(raw)) => (
                [("cache-control", "no-store")],
                Json(serde_json::from_str::<Filter>(&raw).ok()),
            )
                .into_response(),
            Ok(None) => Code::NOT_FOUND.into_response(),
            Err(_) => Code::INTERNAL_SERVER_ERROR.into_response(),
        };
    };
    if done.is_ok() {
        Json(true).into_response()
    } else {
        Code::INTERNAL_SERVER_ERROR.into_response()
    }
}
pub async fn list(s: Session, Json(req): Json<Query>) -> Response {
    let Some(u) = crate::user(&s).await else {
        return Code::UNAUTHORIZED.into_response();
    };
    let site = crate::site();
    let site = if req.filter.body {
        let Ok(site) = crate::db().materialize(site).await else {
            return Code::SERVICE_UNAVAILABLE.into_response();
        };
        site
    } else {
        site
    };
    if req.version.is_some_and(|v| v != site.version) {
        return Code::CONFLICT.into_response();
    }
    let limit = req.limit.unwrap_or(25);
    if !(1..=100).contains(&limit) {
        return Code::BAD_REQUEST.into_response();
    }
    let offset = req.offset.unwrap_or_default();
    let index = site.branch_index(&u.role);
    let rows = match req
        .filter
        .rows(&site, &index.visible, Some((offset, limit)))
    {
        Ok(v) => v,
        Err(e) => return e.into_response(),
    };
    let pages = rows
        .iter()
        .skip(offset)
        .take(limit)
        .map(|i| {
            let p = &site.pages[*i];
            json!({
                "id":p.id, "title":p.title, "slug":p.slug,
                "template":p.template, "published":p.published
            })
        })
        .collect::<Vec<_>>();
    (
        [("cache-control", "no-store")],
        Json(json!({"version":site.version,"pages":pages,"total":rows.len(),"admin":u.admin()})),
    )
        .into_response()
}
