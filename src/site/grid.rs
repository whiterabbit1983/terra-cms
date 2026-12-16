//! Administrator-only, revision-bound previews over the authoritative site.
pub mod queue;
use super::{Resource, Site};
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    version: u64,
    #[serde(default)]
    ids: Vec<u32>,
    filter: Option<super::table::Filter>,
    change: Change,
    approval: Option<String>,
    #[serde(default)]
    compact: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Template {
        name: String,
    },
    Move {
        parent: u32,
    },
    Copy(super::branches::CopyOptions),
    Schedule {
        start: u64,
        end: u64,
    },
    Visibility {
        menu: Option<bool>,
        noindex: Option<bool>,
        hide_list: Option<bool>,
        hide_search: Option<bool>,
        omit_sitemap: Option<bool>,
        title: Option<String>,
        description: Option<String>,
    },
    Fields {
        values: Vec<(String, Option<String>)>,
    },
    Replace {
        find: String,
        replace: String,
    },
    Restore {
        #[serde(default)]
        only: bool,
    },
    Purge,
    Undo,
}
async fn plan(old: &Site, req: &Request) -> Result<Site, &'static str> {
    let selected: HashSet<_> = req.ids.iter().copied().collect();
    if selected.is_empty()
        || selected.len() > 256
        || selected.len() != req.ids.len()
        || selected.iter().any(|id| {
            old.by_id(*id).is_none_or(|p| {
                p.deleted != matches!(req.change, Change::Restore { .. } | Change::Purge)
            })
        })
    {
        return Err("Выберите от 1 до 256 разных страниц подходящего статуса");
    }
    let mut next = old.clone();
    let chosen = |p: &&mut super::Page| selected.contains(&p.id);
    match &req.change {
        Change::Template { name } => {
            if !old.templates.contains_key(name) {
                return Err("Шаблон не найден");
            }
            for p in next.pages.iter_mut().filter(chosen) {
                if !matches!(p.resource, Resource::Document) || !p.model.is_empty() {
                    return Err("Только документы без модели");
                }
                p.template.clone_from(name)
            }
        }
        Change::Move { parent } => {
            next.apply_resources(super::resources::Operation::Batch {
                ids: req.ids.clone(),
                command: super::resources::Command::Move,
                parent: Some(*parent),
            })?;
            if !old.preserves_boundaries(&next) {
                return Err("Переход между границами доступа запрещён");
            }
        }
        Change::Copy(options) => {
            return super::branches::duplicate(old, req.ids.clone(), options);
        }

        Change::Schedule { start, end } => {
            if *start > 253402300799 || *end > 253402300799 || (*end != 0 && start >= end) {
                return Err("Проверьте границы расписания");
            }
            for p in next.pages.iter_mut().filter(chosen) {
                p.start = *start;
                p.end = *end;
            }
        }
        Change::Visibility {
            menu,
            noindex,
            hide_list,
            hide_search,
            omit_sitemap,
            title,
            description,
        } => {
            if title.as_ref().is_some_and(|s| s.len() > 720)
                || description.as_ref().is_some_and(|s| s.len() > 2000)
            {
                return Err("Проверьте длину SEO");
            }
            for p in next.pages.iter_mut().filter(chosen) {
                p.menu = menu.unwrap_or(p.menu);
                p.seo.noindex = noindex.unwrap_or(p.seo.noindex);
                p.seo.hide_list = hide_list.unwrap_or(p.seo.hide_list);
                p.seo.hide_search = hide_search.unwrap_or(p.seo.hide_search);
                p.seo.omit_sitemap = omit_sitemap.unwrap_or(p.seo.omit_sitemap);
                if let Some(v) = title {
                    p.seo.title.clone_from(v)
                }
                if let Some(v) = description {
                    p.seo.description.clone_from(v)
                }
            }
        }
        Change::Fields { values } => {
            let mut keys = HashSet::new();
            if values.is_empty()
                || values.len() > 16
                || values.iter().any(|(k, _)| !keys.insert(k))
                || values
                    .iter()
                    .map(|(k, v)| k.len() + v.as_ref().map_or(0, String::len))
                    .sum::<usize>()
                    .saturating_mul(selected.len())
                    > 2_000_000
            {
                return Err("Проверьте поля и размер изменений");
            }
            for (name, value) in values {
                next.apply_resources(super::resources::Operation::Tv {
                    ids: req.ids.clone(),
                    name: name.clone(),
                    value: value.clone(),
                    reset: value.is_none(),
                })?
            }
        }
        Change::Replace { find, replace } => {
            if find.is_empty() || find.len() > 512 || replace.len() > 4096 {
                return Err("Проверьте длину строк");
            }
            let mut left = 2_000_000usize;
            for p in next.pages.iter_mut().filter(chosen) {
                if !matches!(p.resource, Resource::Document) {
                    return Err("Замена только в документах");
                }
                let count = p.content.matches(find).count();
                if count == 0 {
                    continue;
                }
                let len = (p.content.len() - find.len() * count)
                    .saturating_add(replace.len().saturating_mul(count));
                left = left.checked_sub(len).ok_or("Сократите объём замены")?;
                p.content = p.content.replace(find, replace).into();
            }
        }
        Change::Purge => {
            let mut removed = HashSet::new();
            for p in &old.pages {
                let mut ancestor = Some(p);
                while let Some(q) = ancestor {
                    if selected.contains(&q.id) {
                        if !p.deleted || p.id == 1 || removed.len() >= 1024 {
                            return Err("Можно удалить до 1024 страниц только из корзины");
                        }
                        removed.insert(p.id);
                        break;
                    }
                    ancestor = old.by_id(q.parent);
                }
            }
            next.pages.retain(|p| !removed.contains(&p.id));
            for p in &next.pages {
                if p.fields.iter().any(|(key, value)| {
                    old.variables
                        .get(key)
                        .is_some_and(|tv| tv.kind == "resource")
                        && value.parse::<u32>().is_ok_and(|id| removed.contains(&id))
                }) {
                    return Err("Проверьте ссылки TV на удаляемые страницы");
                }
            }
        }
        Change::Restore { only } => {
            if *only {
                for (i, p) in old.pages.iter().enumerate() {
                    if selected.contains(&p.id) {
                        next.pages[i].deleted = false
                    }
                }
                if req.ids.iter().any(|id| {
                    next.by_id(*id)
                        .and_then(|p| next.by_id(p.parent))
                        .is_none_or(|p| p.deleted)
                }) {
                    return Err("Сначала восстановите родителей");
                }
            } else {
                next.apply_resources(super::resources::Operation::Batch {
                    ids: req.ids.clone(),
                    command: super::resources::Command::Restore,
                    parent: None,
                })?;
            }
            if next
                .pages
                .iter()
                .zip(&old.pages)
                .filter(|(p, q)| p.deleted != q.deleted)
                .count()
                > 1024
            {
                return Err("Восстановите не более 1024 страниц");
            }
        }
        Change::Undo => {
            let previous = crate::db()
                .revision_subset(old.version.saturating_sub(1), &req.ids)
                .await
                .map_err(|_| "Нет предыдущей версии")?;
            if !old.same_elements(&previous) {
                return Err(
                    "Вместе со страницами менялись настройки или элементы. Проверьте историю сайта",
                );
            }
            for p in next.pages.iter_mut().filter(chosen) {
                match previous.by_id(p.id) {
                    Some(q) if !q.deleted => p.clone_from(q),
                    Some(_) => return Err("Используйте корзину"),
                    None => p.deleted = true,
                }
            }
            next.validate_change(old)?;
            if next
                .pages
                .iter()
                .any(|p| !p.deleted && next.by_id(p.parent).is_some_and(|q| q.deleted))
                || !old.preserves_boundaries(&next)
            {
                return Err("Проверьте потомков и границы доступа");
            }
        }
    }
    Ok(next)
}
fn report(old: &Site, next: &Site, routes: bool) -> Result<Vec<Value>, &'static str> {
    let mut changes = Vec::new();
    let mut budget = 4_000_000usize;
    for p in &next.pages {
        let before = old.by_id(p.id);
        // Appended copies cannot move existing routes.
        let paths = (routes || before.is_none())
            .then(|| (before.and_then(|q| old.path(q, true)), next.path(p, true)));
        if before == Some(p) && paths.as_ref().is_none_or(|(a, b)| a == b) {
            continue;
        }
        let a = json!(before);
        let b = json!(p);
        let mut diff = serde_json::Map::new();
        for key in a
            .as_object()
            .into_iter()
            .chain(b.as_object())
            .flat_map(|m| m.keys())
        {
            if a[key] != b[key] {
                diff.insert(key.clone(), json!([a[key], b[key]]));
            }
        }
        if let Some(paths) = paths {
            diff.insert("path".into(), json!(paths));
        }
        let item = json!({"id":p.id,"title":p.title,"changes":diff});
        budget = budget
            .checked_sub(serde_json::to_vec(&item).unwrap().len())
            .ok_or("Сократите объём изменений")?;
        changes.push(item);
    }
    if next.pages.len() < old.pages.len() {
        let kept: HashSet<_> = next.pages.iter().map(|p| p.id).collect();
        for p in old.pages.iter().filter(|p| !kept.contains(&p.id)) {
            let item = json!({"id":p.id,"title":p.title,"changes":{"purge":[true,null]}});
            budget = budget
                .checked_sub(serde_json::to_vec(&item).unwrap().len())
                .ok_or("Сократите объём изменений")?;
            changes.push(item);
        }
    }
    if changes.is_empty() {
        return Err("Нет изменений");
    }
    Ok(changes)
}
pub async fn manage(s: Session, Json(req): Json<Request>) -> Response {
    let Some(user) = crate::user(&s)
        .await
        .filter(|u| u.admin() && u.allows("direct"))
    else {
        return Code::FORBIDDEN.into_response();
    };
    let Some(login) = crate::sessions::handle(&s, crate::sessions::MANAGER) else {
        return Code::FORBIDDEN.into_response();
    };
    execute(&user, req, &login, None).await
}
// Plan on an immutable revision. Bound concurrent planners independently of the writer.
static PLANNERS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
async fn execute(user: &crate::User, mut req: Request, login: &str, job: Option<&str>) -> Response {
    let _permit = PLANNERS
        .acquire()
        .await
        .expect("planner semaphore never closes");
    let origin = crate::site();
    let Ok(old) = crate::db().materialize(origin.clone()).await else {
        return Code::SERVICE_UNAVAILABLE.into_response();
    };
    if req.version != old.version {
        return (Code::CONFLICT, "Обновите сайт").into_response();
    }
    if let Some(filter) = &req.filter {
        if !req.ids.is_empty() {
            return Code::BAD_REQUEST.into_response();
        }
        let index = old.branch_index(&user.role);
        let rows = match filter.rows(&old, &index.visible, None) {
            Ok(v) => v,
            Err(e) => return e.into_response(),
        };
        if rows.is_empty() || rows.len() > 256 {
            return (
                Code::UNPROCESSABLE_ENTITY,
                "Сузьте выборку до 1–256 страниц",
            )
                .into_response();
        }
        req.ids = rows.iter().map(|i| old.pages[*i].id).collect();
    }
    let mut next = match plan(&old, &req).await {
        Ok(v) => v,
        Err(e) => return (Code::UNPROCESSABLE_ENTITY, e).into_response(),
    };
    let changes = match report(
        &old,
        &next,
        matches!(req.change, Change::Move { .. } | Change::Undo),
    ) {
        Ok(v) => v,
        Err(e) => return (Code::UNPROCESSABLE_ENTITY, e).into_response(),
    };
    let background = changes.len() > 256
        && matches!(
            req.change,
            Change::Copy(_) | Change::Purge | Change::Restore { .. }
        );
    if background && req.approval.is_some() && job.is_none() {
        return (
            Code::UNPROCESSABLE_ENTITY,
            "Подтвердите крупную операцию через очередь",
        )
            .into_response();
    }
    if let Some(id) = job
        && queue::planned(id, changes.len()).await.is_err()
    {
        return Code::SERVICE_UNAVAILABLE.into_response();
    }
    let token = crate::store::digest(
        &serde_json::to_string(&(
            "grid:2",
            req.version,
            &req.ids,
            &req.filter,
            &req.change,
            &changes,
        ))
        .unwrap(),
    );
    let _guard = crate::SAVE.lock().await;
    if !std::sync::Arc::ptr_eq(&origin, &crate::site()) {
        return Code::CONFLICT.into_response();
    }
    if !matches!(queue::authorized(login, &user.name).await, Ok(true)) {
        return Code::FORBIDDEN.into_response();
    }
    if let Some(approval) = req.approval {
        if approval != token {
            return (Code::CONFLICT, "Проверьте изменения заново").into_response();
        }
        return crate::commit(user, &old, next, !req.compact).await;
    }
    if let Err(response) = crate::prepare_commit(user, &old, &mut next).await {
        return response;
    }
    (
        [("cache-control", "no-store")],
        Json(json!({"changes":changes,"approval":token,"background":background})),
    )
        .into_response()
}
