use super::{Fields, Page, Site};
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    format: u8,
    source_version: u64,
    roots: Vec<u32>,
    types: Fields,
    pages: Vec<Page>,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Export { version: u64, roots: Vec<u32> },
}

fn export(site: &Site, roots: Vec<u32>) -> Result<Bundle, &'static str> {
    let selected: HashSet<_> = roots.iter().copied().collect();
    if roots.is_empty() || roots.len() > 32 || selected.len() != roots.len() {
        return Err("Выберите от 1 до 32 разных веток");
    }
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for p in &site.pages {
        children.entry(p.parent).or_default().push(p.id)
    }
    let mut stack = roots.clone();
    let mut ids = HashSet::new();
    while let Some(id) = stack.pop() {
        let Some(p) = site.by_id(id) else {
            return Err("Ресурс не найден");
        };
        if p.deleted && !selected.contains(&id) {
            continue;
        }
        if id == 1 || p.deleted || !p.domain.is_empty() || !ids.insert(id) {
            return Err("Выберите непересекающиеся ветки без корней доменов и корзины");
        }
        if ids.len() > 256 {
            return Err("Не более 256 ресурсов");
        }
        let mut parent = Some(p);
        while let Some(q) = parent {
            if !q.audience.is_empty() || q.deleted {
                return Err("Нельзя экспортировать закрытые ветки");
            }
            parent = site.by_id(q.parent);
        }
        if let Some(items) = children.get(&id) {
            stack.extend(items)
        }
    }
    let mut types = Fields::new();
    let mut pages = Vec::new();
    for page in site.pages.iter().filter(|p| ids.contains(&p.id)) {
        let mut p = page.clone();
        if selected.contains(&p.id) {
            p.parent = 0
        }
        for key in p.fields.keys() {
            if let Some(tv) = site.variables.get(key) {
                types.insert(key.clone(), tv.kind.clone());
            }
        }
        pages.push(p)
    }
    Ok(Bundle {
        format: 1,
        source_version: site.version,
        roots,
        types,
        pages,
    })
}
pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(_user) = crate::user(&s).await.filter(|u| u.admin()) else {
        return Code::FORBIDDEN.into_response();
    };
    let site = crate::site();
    match cmd {
        Command::Export { version, roots } => {
            if version != site.version {
                return Code::CONFLICT.into_response();
            }
            match export(&site, roots) {
                Ok(bundle) if serde_json::to_vec(&bundle).unwrap().len() <= 8_000_000 => {
                    ([("cache-control", "no-store")], Json(bundle)).into_response()
                }
                Ok(_) => Code::PAYLOAD_TOO_LARGE.into_response(),
                Err(e) => (Code::UNPROCESSABLE_ENTITY, e).into_response(),
            }
        }
    }
}
