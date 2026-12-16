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
    Export {
        version: u64,
        roots: Vec<u32>,
    },
    Import {
        version: u64,
        parent: u32,
        bundle: Box<Bundle>,
        approval: Option<String>,
    },
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CopyOptions {
    parent: u32,
    suffix: String,
    #[serde(default)]
    preserve: bool,
    descendants: Option<Vec<u32>>,
    #[serde(default)]
    unique: bool,
    #[serde(default)]
    rewrite: bool,
}
pub(super) fn duplicate(
    site: &Site,
    ids: Vec<u32>,
    options: &CopyOptions,
) -> Result<Site, &'static str> {
    let parent = options.parent;
    let suffix = options.suffix.as_str();
    if suffix.len() > 32
        || !suffix
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
    {
        return Err("Проверьте суффикс копии");
    }
    let mut bundle = export(site, ids, options.descendants.as_deref(), 1024)?;
    let mut used = HashSet::new();
    if options.unique {
        for p in &site.pages {
            if p.parent == parent {
                used.insert(p.slug.clone());
            }
        }
    }
    for p in &mut bundle.pages {
        if p.parent == 0 {
            p.slug.push_str(suffix);
            if options.unique {
                let base = p.slug.clone();
                let mut probe = p.clone();
                probe.parent = parent;
                let candidate = (1..=10000)
                    .find_map(|i| {
                        let slug = if i == 1 {
                            base.clone()
                        } else {
                            format!("{base}-{i}")
                        };
                        if matches!(slug.as_str(), "admin" | "files" | "media" | "account")
                            || used.contains(&slug)
                        {
                            return None;
                        }
                        probe.slug.clone_from(&slug);
                        let path = site.path(&probe, true)?;
                        (!site.redirects.contains_key(&path)).then_some(slug)
                    })
                    .ok_or("Не удалось подобрать свободный адрес")?;
                used.insert(candidate.clone());
                p.slug = candidate;
            }
        }
    }
    let (mut next, map) = plan(site, parent, bundle, 1024)?;
    if options.rewrite {
        let mut urls = HashMap::new();
        for (old, new) in &map {
            let from = site.path(site.by_id(*old).unwrap(), true).unwrap();
            let to = next.path(next.by_id(*new).unwrap(), true).unwrap();
            if from.starts_with("//") || to.starts_with("//") {
                return Err("Проверьте домены ссылок");
            }
            urls.insert(from, to);
        }
        for i in site.pages.len()..next.pages.len() {
            let page = &mut next.pages[i];
            let mut body = String::new();
            let mut last = 0;
            for (offset, path) in inline_links(&page.content) {
                if offset < last {
                    continue;
                }
                if let Some(target) = urls.get(path) {
                    body.push_str(&page.content[last..offset]);
                    body.push_str(target);
                    last = offset + path.len();
                    if body.len() > 4_000_000 {
                        return Err("Слишком большой текст");
                    }
                }
            }
            if last != 0 {
                body.push_str(&page.content[last..]);
                if body.len() > 4_000_000 {
                    return Err("Слишком большой текст");
                }
                page.content = body.into()
            }
        }
    }
    if options.preserve {
        let start = site.pages.len();
        for (src, id) in &map {
            let p = site.by_id(*src).unwrap();
            let i = (start..next.pages.len())
                .find(|&i| next.pages[i].id == *id)
                .unwrap();
            let copy = &mut next.pages[i];
            copy.published = p.published;
            copy.start = p.start;
            copy.end = p.end;
            // Only detached ancestors lose their publication constraints.
            if !map.contains_key(&p.parent) {
                let mut ancestor = site.by_id(p.parent);
                while let Some(q) = ancestor {
                    if !q.published
                        || q.start != 0
                        || q.end != 0
                        || site
                            .contexts
                            .get(&q.id.to_string())
                            .is_some_and(|c| c.disabled)
                    {
                        return Err("Проверьте доступность исходной ветки");
                    }
                    ancestor = site.by_id(q.parent);
                }
            }
        }
        next.validate_change(site)?;
    }
    Ok(next)
}
// Accept only a complete inline anchor with quoted attributes. Keep byte
// offsets in the original source; never serialize a parsed DOM over Markdown.
fn anchor(tag: &str) -> Option<(usize, &str)> {
    let mut rest = tag
        .strip_prefix("<a")
        .or_else(|| tag.strip_prefix("<A"))?
        .strip_suffix('>')?;
    let mut result = None;
    while !rest.trim().is_empty() {
        if !rest.starts_with(char::is_whitespace) {
            return None;
        }
        let (key, value) = rest.trim_start().split_once('=')?;
        let key = key.trim_end();
        if key.is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_:".contains(&b))
        {
            return None;
        }
        let value = value.trim_start();
        let quote = value.chars().next()?;
        if !matches!(quote, '\'' | '"') {
            return None;
        }
        let (literal, tail) = value[1..].split_once(quote)?;
        if key.eq_ignore_ascii_case("href") {
            if result.is_some() || !literal.starts_with('/') || literal.starts_with("//") {
                return None;
            }
            result = Some((
                tag.len() - tail.len() - literal.len() - 2,
                literal.split(['?', '#']).next()?,
            ));
        }
        rest = tail;
    }
    result
}
pub(super) fn inline_links(text: &str) -> impl Iterator<Item = (usize, &str)> {
    use pulldown_cmark::{Event, LinkType, Parser, Tag};
    Parser::new(text)
        .into_offset_iter()
        .filter_map(move |(event, range)| {
            if matches!(event, Event::InlineHtml(_)) {
                let (offset, path) = anchor(text.get(range.clone())?)?;
                return Some((range.start + offset, path));
            }
            let Event::Start(Tag::Link {
                link_type: LinkType::Inline,
                dest_url,
                ..
            }) = event
            else {
                return None;
            };
            let link = text.get(range.clone())?;
            let offset = range.start + link.rfind("](")? + 2;
            let literal = text.get(offset..range.end)?.strip_suffix(')')?;
            if literal != dest_url.as_ref()
                || !literal.starts_with('/')
                || literal.starts_with("//")
            {
                return None;
            }
            Some((offset, literal.split(['?', '#']).next()?))
        })
}
#[test]
fn literal_anchor_offsets() {
    let text = r#"Текст <A title="x" HREF = '/a?x#f' class="link">A</A> <a href="//other/a">x</a> `<a href="/b">` [m](/c)"#;
    let links: Vec<_> = inline_links(text)
        .map(|(i, p)| &text[i..i + p.len()])
        .collect();
    assert_eq!(links, ["/a", "/c"]);
}
fn export(
    site: &Site,
    roots: Vec<u32>,
    descendants: Option<&[u32]>,
    limit: usize,
) -> Result<Bundle, &'static str> {
    let selected: HashSet<_> = roots.iter().copied().collect();
    if roots.is_empty() || roots.len() > 32 || selected.len() != roots.len() {
        return Err("Выберите от 1 до 32 разных веток");
    }
    let include = descendants.map(|ids| ids.iter().copied().collect::<HashSet<_>>());
    if let Some(set) = &include
        && (set.len() + roots.len() > limit
            || set.len() != descendants.unwrap().len()
            || !set.is_disjoint(&selected))
    {
        return Err("Проверьте выбор потомков");
    }
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for p in &site.pages {
        if include.as_ref().is_none_or(|set| set.contains(&p.id)) {
            children.entry(p.parent).or_default().push(p.id)
        }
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
        if ids.len() > limit {
            return Err("Слишком много ресурсов в ветке");
        }
        let mut parent = Some(p);
        while let Some(q) = parent {
            if selected.contains(&id) && q.id != id && selected.contains(&q.id) {
                return Err("Корни пересекаются");
            }
            if !q.audience.is_empty() || q.deleted {
                return Err("Нельзя экспортировать закрытые ветки");
            }
            parent = site.by_id(q.parent);
        }
        if let Some(items) = children.get(&id) {
            stack.extend(items)
        }
    }
    if include.as_ref().is_some_and(|s| !s.is_subset(&ids)) {
        return Err("Выберите потомков вместе с промежуточными родителями");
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
fn plan(
    site: &Site,
    parent: u32,
    bundle: Bundle,
    limit: usize,
) -> Result<(Site, std::collections::BTreeMap<u32, u32>), &'static str> {
    if !site.by_id(parent).is_some_and(|p| !p.deleted)
        || bundle.format != 1
        || bundle.pages.is_empty()
        || bundle.pages.len() > limit
        || bundle.roots.is_empty()
        || bundle.roots.len() > 32
        || serde_json::to_vec(&bundle).unwrap().len() > 8_000_000
    {
        return Err("Проверьте назначение, формат и размер ветки");
    }
    let mut ids = std::collections::BTreeMap::new();
    let mut last = site.pages.iter().map(|p| p.id).max().unwrap_or_default();
    let mut roots: HashSet<_> = bundle.roots.iter().copied().collect();
    if roots.len() != bundle.roots.len() {
        return Err("Повтор корней");
    }
    for p in &bundle.pages {
        last = last.checked_add(1).ok_or("Нет свободных ID")?;
        if p.id == 0
            || ids.insert(p.id, last).is_some()
            || p.deleted
            || !p.domain.is_empty()
            || !p.audience.is_empty()
            || roots.remove(&p.id) != (p.parent == 0)
        {
            return Err("Проверьте корни и ID ветки");
        }
    }
    if !roots.is_empty() {
        return Err("Не найдены корни");
    }
    let remap = |value: &mut String| -> Result<(), &'static str> {
        let id = value
            .parse::<u32>()
            .ok()
            .and_then(|id| ids.get(&id))
            .ok_or("Ссылка на ресурс вне ветки")?;
        *value = id.to_string();
        Ok(())
    };
    let mut next = site.clone();
    for mut p in bundle.pages {
        p.id = ids[&p.id];
        p.parent = if p.parent == 0 {
            parent
        } else {
            *ids.get(&p.parent).ok_or("Нет родителя")?
        };
        p.published = false;
        p.menu = false;
        p.start = 0;
        p.end = 0;
        p.fields.remove("translation");
        match &mut p.resource {
            super::Resource::Static(_) => return Err("Файловые страницы переносите отдельно"),
            super::Resource::Weblink(v)
                if v.starts_with("https://") || v.starts_with("http://") => {}
            super::Resource::Symlink(v) | super::Resource::Weblink(v) => remap(v)?,
            _ => {}
        }
        let record = &mut *p;
        for (key, value) in &mut record.fields {
            let target = site.variables.get(key);
            if target.map(|v| &v.kind) != bundle.types.get(key)
                || target.is_some_and(|v| !v.template.is_empty() && v.template != record.template)
            {
                return Err("Несовместимая привязка TV");
            }
            if !value.is_empty() && target.is_some_and(|v| v.kind == "resource") {
                remap(value)?
            }
        }
        next.pages.push(p);
    }
    next.validate_change(site)?;
    Ok((next, ids))
}
pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(user) = crate::user(&s).await.filter(|u| u.admin()) else {
        return Code::FORBIDDEN.into_response();
    };
    let Ok(site) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    match cmd {
        Command::Import {
            version,
            parent,
            bundle,
            approval,
        } => {
            if version != site.version {
                return Code::CONFLICT.into_response();
            }
            let (next, ids) = match plan(&site, parent, *bundle, 256) {
                Ok(result) => result,
                Err(msg) => return (Code::UNPROCESSABLE_ENTITY, msg).into_response(),
            };
            let pages: Vec<_> = next.pages.iter().skip(site.pages.len()).collect();
            let token = crate::store::digest(
                &serde_json::to_string(&("branches:1", version, parent, &ids, &pages)).unwrap(),
            );
            if let Some(approval) = approval {
                if token != approval {
                    return Code::CONFLICT.into_response();
                }
                return crate::commit(&user, &site, next, false).await;
            }
            let routes: Vec<_> = pages.iter().map(|p| (p.id, next.path(p, true))).collect();
            (
                [("cache-control", "no-store")],
                Json(serde_json::json!({"approval":token,"ids":ids,"routes":routes,"pages":pages})),
            )
                .into_response()
        }
        Command::Export { version, roots } => {
            if version != site.version {
                return Code::CONFLICT.into_response();
            }
            match export(&site, roots, None, 256) {
                Ok(bundle) if serde_json::to_vec(&bundle).unwrap().len() <= 8_000_000 => {
                    ([("cache-control", "no-store")], Json(bundle)).into_response()
                }
                Ok(_) => Code::PAYLOAD_TOO_LARGE.into_response(),
                Err(e) => (Code::UNPROCESSABLE_ENTITY, e).into_response(),
            }
        }
    }
}
