mod audit;
pub mod branches;
mod categories;
pub mod customize;
pub mod editorial;
pub mod elements;
pub mod grid;
pub mod management;
mod pages;
pub mod references;
pub mod resources;
pub(crate) mod routes;
pub(crate) mod rows;
pub mod table;
pub mod team;
pub mod transfer;
mod tree_rules;
use crate::render;
use pulldown_cmark::{Parser, html};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashSet};

pub(crate) mod bundle;
pub mod components;
mod layout;
pub(crate) mod lists;
mod lookup;
pub(crate) mod search;
mod seo;
mod variables;

type Fields = BTreeMap<String, String>;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
struct Variable {
    template: String,
    kind: String,
    fallback: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    binding: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    output: String,
    options: Vec<String>,
}

pub(crate) fn valid_date(value: &str) -> bool {
    if value.len() != 10 || !value.is_ascii() {
        return false;
    }
    let (year, rest) = value.split_at(4);
    let Some((month, day)) = rest.strip_prefix('-').and_then(|v| v.split_once('-')) else {
        return false;
    };
    if month.len() != 2
        || day.len() != 2
        || !year
            .bytes()
            .chain(month.bytes())
            .chain(day.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return false;
    }
    let Ok(month) = time::Month::try_from(month.parse::<u8>().unwrap()) else {
        return false;
    };
    year != "0000"
        && time::Date::from_calendar_date(year.parse().unwrap(), month, day.parse().unwrap())
            .is_ok()
}

impl Variable {
    fn accepts(&self, value: &str) -> bool {
        value.is_empty()
            || match self.kind.as_str() {
                "number" => value.parse::<f64>().is_ok_and(f64::is_finite),
                "select" | "radio" => self.options.iter().any(|x| x == value),
                "checkbox" => matches!(value, "0" | "1"),
                "multiselect" => {
                    let mut seen = HashSet::new();
                    value
                        .split('|')
                        .all(|v| seen.insert(v) && self.options.iter().any(|o| o == v))
                }
                "color" => {
                    value.len() == 7
                        && value.starts_with('#')
                        && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
                }
                "resource" => value
                    .parse::<u32>()
                    .is_ok_and(|id| id > 0 && id.to_string() == value),
                "date" => valid_date(value),
                "repeater" | "gallery" | "blocks" => self.rows(value).is_some(),
                "time" => {
                    value.len() == 5
                        && value.split_once(':').is_some_and(|(h, m)| {
                            h.len() == 2
                                && m.len() == 2
                                && h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit())
                                && h.parse::<u8>().unwrap() < 24
                                && m.parse::<u8>().unwrap() < 60
                        })
                }
                "image" => value
                    .strip_prefix("/media/")
                    .is_some_and(|id| id.parse::<u64>().is_ok()),
                "custom" => {
                    value.len() <= 16384
                        && match self.options.first().map(String::as_str) {
                            Some("number") => value.parse::<f64>().is_ok_and(f64::is_finite),
                            Some("date") => valid_date(value),
                            Some("text" | "textarea") => true,
                            _ => false,
                        }
                }
                "text" | "textarea" => true,
                _ => false,
            }
    }
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
struct Policy {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    contexts: Vec<u32>,
    groups: Vec<String>,
    grants: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
struct Model {
    #[serde(default)]
    handler: String,
    label: String,
    template: String,
    required: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
struct SettingSpec {
    group: String,
    label: String,
    kind: String,
    required: bool,
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
struct BlockSet {
    field: String,
    data: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Site {
    #[serde(skip)]
    lookup: lookup::Lookup,
    #[serde(skip)]
    pub(crate) deferred: std::sync::Arc<std::collections::HashMap<u32, String>>,
    #[serde(skip)]
    search_index: std::sync::Arc<std::sync::OnceLock<Option<search::Index>>>,
    pub version: u64,
    pub pages: pages::Pages,
    templates: Fields,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    themes: Fields,
    chunks: Fields,
    #[serde(default)]
    snippets: Fields,
    #[serde(default)]
    plugins: Fields,
    #[serde(default)]
    settings: Fields,
    #[serde(default)]
    setting_specs: BTreeMap<String, SettingSpec>,
    #[serde(default)]
    redirects: BTreeMap<String, routes::Redirect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    slug_rules: Option<routes::SlugRules>,
    #[serde(default)]
    error_pages: BTreeMap<String, u32>,
    #[serde(default)]
    element_files: Fields,
    #[serde(default)]
    dictionaries: BTreeMap<String, Fields>,
    #[serde(default)]
    context_settings: BTreeMap<String, Fields>,
    #[serde(default)]
    contexts: BTreeMap<String, routes::Context>,
    #[serde(default)]
    crawlers: BTreeMap<String, seo::Crawler>,
    #[serde(default)]
    pub(crate) crop_presets: BTreeMap<String, [u32; 2]>,
    #[serde(default)]
    block_library: BTreeMap<String, BlockSet>,
    #[serde(default)]
    models: BTreeMap<String, Model>,
    #[serde(default)]
    object_denials: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    #[serde(default)]
    pub(crate) webforms: BTreeMap<String, crate::webforms::Definition>,
    #[serde(default)]
    pub(crate) community: crate::visitors::Community,
    #[serde(default)]
    variables: BTreeMap<String, Variable>,
    #[serde(default)]
    groups: BTreeMap<String, Vec<u32>>,
    #[serde(default)]
    policies: BTreeMap<String, Policy>,
    #[serde(default)]
    categories: Fields,
    #[serde(default)]
    category_parents: Fields,
    #[serde(default)]
    category_access: BTreeMap<String, Fields>,
    #[serde(default)]
    forms: BTreeMap<String, customize::Form>,
    #[serde(default)]
    pub(crate) dashboards: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    workspaces: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize, Serialize, Default, PartialEq, Clone)]
#[serde(tag = "type", content = "target", rename_all = "lowercase")]
enum Resource {
    #[default]
    Document,
    Weblink(String),
    Symlink(String),
    Static(String),
}

pub enum Output {
    Redirect(u16, String),
    Html { body: String, cacheable: bool },
}

fn temporary() -> u16 {
    302
}

/// Committed pages are immutable. Drafts copy only records they actually mutate.
#[derive(Clone)]
pub struct Page(std::sync::Arc<PageData>);
impl std::ops::Deref for Page {
    type Target = PageData;
    fn deref(&self) -> &PageData {
        &self.0
    }
}
impl std::ops::DerefMut for Page {
    fn deref_mut(&mut self) -> &mut PageData {
        std::sync::Arc::make_mut(&mut self.0)
    }
}
impl PartialEq for Page {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}
impl Serialize for Page {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.as_ref().serialize(s)
    }
}
impl<'de> Deserialize<'de> for Page {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        PageData::deserialize(d).map(|p| Self(std::sync::Arc::new(p)))
    }
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
pub struct PageData {
    #[serde(default)]
    pub(crate) format: routes::Format,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) mime: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    suffix: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cache_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    model: String,
    #[serde(default)]
    resource: Resource,
    #[serde(default)]
    mirror_local: bool,
    #[serde(default)]
    seo: seo::Seo,
    #[serde(default = "temporary")]
    redirect_status: u16,
    pub id: u32,
    pub(crate) parent: u32,
    slug: String,
    title: String,
    pub(crate) content: std::sync::Arc<str>,
    template: String,
    fields: Fields,
    published: bool,
    menu: bool,
    #[serde(default)]
    deleted: bool,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    domain: String,
    #[serde(default)]
    audience: Vec<String>,
    #[serde(default)]
    start: u64,
    #[serde(default)]
    end: u64,
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn markdown(content: &str) -> String {
    let mut body = String::new();
    html::push_html(&mut body, Parser::new(content));
    ammonia::clean(&body)
}

impl Site {
    pub(crate) fn sources(&self) -> std::collections::BTreeMap<String, &str> {
        [
            ("templates", &self.templates),
            ("chunks", &self.chunks),
            ("snippets", &self.snippets),
            ("plugins", &self.plugins),
        ]
        .into_iter()
        .flat_map(|(kind, map)| {
            map.iter()
                .map(move |(key, value)| (format!("{kind}:{key}"), value.as_str()))
        })
        .filter(|(key, _)| !self.element_files.contains_key(key))
        .collect()
    }

    pub(crate) fn uses_guest(&self, name: &str) -> bool {
        self.models.values().any(|m| m.handler == name)
            || self
                .variables
                .values()
                .any(|v| v.kind == "custom" && v.options.get(1).is_some_and(|s| s == name))
    }
    pub fn same_elements(&self, other: &Self) -> bool {
        self.templates == other.templates
            && self.chunks == other.chunks
            && self.same_configuration(other)
    }

    fn same_configuration(&self, other: &Self) -> bool {
        self.block_library == other.block_library && self.same_non_library_configuration(other)
    }
    fn same_non_library_configuration(&self, other: &Self) -> bool {
        self.category_access == other.category_access
            && self.snippets == other.snippets
            && self.plugins == other.plugins
            && self.settings == other.settings
            && self.setting_specs == other.setting_specs
            && self.slug_rules == other.slug_rules
            && self.redirects == other.redirects
            && self.error_pages == other.error_pages
            && self.element_files == other.element_files
            && self.dictionaries == other.dictionaries
            && self.context_settings == other.context_settings
            && self.contexts == other.contexts
            && self.crawlers == other.crawlers
            && self.community == other.community
            && self.webforms == other.webforms
            && self.themes == other.themes
            && self.models == other.models
            && self.object_denials == other.object_denials
            && self.crop_presets == other.crop_presets
            && self.variables == other.variables
            && self.groups == other.groups
            && self.policies == other.policies
            && self.categories == other.categories
            && self.category_parents == other.category_parents
            && self.forms == other.forms
            && self.dashboards == other.dashboards
            && self.workspaces == other.workspaces
    }

    pub fn has_role(&self, name: &str) -> bool {
        self.policies.contains_key(name)
    }

    pub fn policy(&self, role: &str, grant: &str) -> bool {
        self.policies
            .get(role)
            .is_some_and(|p| p.grants.iter().any(|g| g == grant))
    }

    fn context_allowed<'a>(&'a self, mut page: &'a Page, policy: &Policy) -> bool {
        if policy.contexts.is_empty() {
            return true;
        }
        for _ in 0..=32 {
            if page.id == 1 || !page.domain.is_empty() {
                return policy.contexts.contains(&page.id);
            }
            let Some(parent) = self.by_id(page.parent) else {
                return false;
            };
            page = parent;
        }
        false
    }

    fn in_group<'a>(&'a self, mut page: &'a Page, policy: &Policy) -> bool {
        if !self.context_allowed(page, policy) {
            return false;
        }
        loop {
            if policy.groups.iter().any(|g| {
                g == "*"
                    || self
                        .groups
                        .get(g)
                        .is_some_and(|roots| roots.contains(&page.id))
            }) {
                return true;
            }
            let Some(parent) = self.by_id(page.parent) else {
                return false;
            };
            page = parent;
        }
    }

    fn denied<'a>(&'a self, role: &str, mut page: &'a Page, action: &str) -> bool {
        if role == "admin" || self.object_denials.is_empty() {
            return false;
        }
        for _ in 0..=32 {
            if self
                .object_denials
                .get(&page.id.to_string())
                .and_then(|m| m.get(role))
                .is_some_and(|rules| rules.iter().any(|r| r == "read" || r == action))
            {
                return true;
            }
            if page.id == 1 {
                return false;
            }
            let Some(parent) = self.by_id(page.parent) else {
                return true;
            };
            page = parent;
        }
        true
    }
    pub fn can_draft(&self, role: &str, id: u32) -> bool {
        self.by_id(id).is_some_and(|p| {
            !self.denied(role, p, "edit")
                && !p.deleted
                && (matches!(role, "admin" | "editor")
                    || self
                        .policies
                        .get(role)
                        .is_some_and(|policy| self.in_group(p, policy)))
        })
    }

    pub(crate) fn inspect_role(&self, role: &str, id: u32) -> Option<serde_json::Value> {
        let page = self.by_id(id)?;
        let admin = role == "admin";
        let grant = |action: &str| admin || role == "editor" || self.policy(role, action);
        let edit = grant("edit") && self.can_draft(role, id);
        Some(
            json!({"read":self.readable(role,page),"edit":edit,"publish":edit&&grant("publish")&&!self.denied(role,page,"publish"),"mandatory":editorial::needs_review(role)}),
        )
    }
    fn readable(&self, role: &str, p: &Page) -> bool {
        if self.denied(role, p, "read") {
            return false;
        }
        matches!(role, "admin" | "viewer" | "editor")
            || self.policies.get(role).is_some_and(|policy| {
                self.in_group(p, policy)
                    || (self.policy(role, "read_all") && self.context_allowed(p, policy))
            })
    }

    pub fn manager_view(&self, role: &str) -> serde_json::Value {
        let mut view = json!(self);
        self.mask_sources(role, &mut view);
        for (i, p) in self.pages.iter().enumerate() {
            if !self.readable(role, p) {
                view["pages"][i]["seo"] = json!(seo::Seo::default());
                view["pages"][i]["content"] = json!("");
                view["pages"][i]["resource"] = json!(Resource::Document);
                view["pages"][i]["redirect_status"] = json!(302);
                view["pages"][i]["mirror_local"] = json!(false);
                view["pages"][i]["fields"] = json!({});
                view["pages"][i]["restricted"] = json!(true);
            }
        }
        view
    }

    pub fn restore_masked(&self, next: &mut Self, role: &str) -> bool {
        for q in &mut next.pages {
            if let Some(p) = self.by_id(q.id)
                && !self.readable(role, p)
            {
                if !q.content.is_empty()
                    || !q.fields.is_empty()
                    || q.resource != Resource::Document
                    || q.mirror_local
                    || q.seo != seo::Seo::default()
                    || q.redirect_status != 302
                {
                    return false;
                }
                q.resource.clone_from(&p.resource);
                q.mirror_local = p.mirror_local;
                q.seo.clone_from(&p.seo);
                q.redirect_status = p.redirect_status;
                q.content.clone_from(&p.content);
                q.fields.clone_from(&p.fields);
            }
        }
        true
    }

    pub fn events(&self, next: &Self) -> Result<(), &'static str> {
        self.check_custom_values(next)?;
        let mut events: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        for p in &next.pages {
            let previous = self.by_id(p.id);
            if let Some(old) = previous
                && old != p
            {
                events.entry("update").or_default().push(p.id);
                if old.parent != p.parent
                    || old.slug != p.slug
                    || old.domain != p.domain
                    || old.suffix != p.suffix
                    || old.format != p.format
                {
                    events.entry("move_resource").or_default().push(p.id);
                }
                if (old.start, old.end) != (p.start, p.end) {
                    events.entry("schedule").or_default().push(p.id);
                }
            }
            if previous.is_none() {
                events.entry("create").or_default().push(p.id)
            }
            if previous.is_some_and(|q| q.deleted) != p.deleted {
                events
                    .entry(if p.deleted { "trash" } else { "restore" })
                    .or_default()
                    .push(p.id)
            }
            if previous.is_some_and(|q| q.published) != p.published {
                events
                    .entry(if p.published { "publish" } else { "unpublish" })
                    .or_default()
                    .push(p.id)
            }
        }
        let remaining: HashSet<_> = next.pages.iter().map(|p| p.id).collect();
        for p in &self.pages {
            if !remaining.contains(&p.id) {
                events.entry("purge").or_default().push(p.id)
            }
        }
        for (event, ids) in events {
            crate::packages::validate(event, json!(ids).to_string())?
        }
        Ok(())
    }

    // Both snapshots have already passed tree validation. Scope checks apply to
    // both sides of moves; only administrators may permanently purge records.
    pub fn permits(&self, next: &Self, role: &str) -> bool {
        let full = role == "editor";
        let grant = |g: &str| full || self.policy(role, g);
        let scope = |s: &Self, p: &Page| {
            !s.denied(role, p, "edit")
                && (full
                    || self
                        .policies
                        .get(role)
                        .is_some_and(|policy| s.in_group(p, policy)))
        };
        if !self.allowed_elements(next, role) || !grant("edit") || !self.preserves_boundaries(next)
        {
            return false;
        }
        let mut previous = Vec::new();
        let mut following = Vec::new();
        for p in &self.pages {
            let Some(q) = next.by_id(p.id) else {
                return false;
            };
            if !scope(self, p) {
                previous.push(p.id)
            }
            if !scope(next, q) {
                following.push(p.id)
            }
            if !self.object_denials.is_empty()
                && ["read", "edit", "publish", "trash", "create"]
                    .iter()
                    .any(|a| self.denied(role, p, a) != next.denied(role, q, a))
            {
                return false;
            }
            if p == q {
                continue;
            }
            if !scope(self, p)
                || !scope(next, q)
                || p.domain != q.domain
                || p.format != q.format
                || p.suffix != q.suffix
                || p.mime != q.mime
                || p.cache_seconds != q.cache_seconds
                || p.model != q.model
            {
                return false;
            }
            if (p.resource != q.resource
                || p.mirror_local != q.mirror_local
                || p.redirect_status != q.redirect_status
                || p.published != q.published
                || p.start != q.start
                || p.end != q.end
                || p.parent != q.parent
                || p.slug != q.slug
                || p.lang != q.lang)
                && (!grant("publish") || self.denied(role, p, "publish"))
            {
                return false;
            }
            if p.deleted != q.deleted && (!grant("trash") || self.denied(role, p, "trash")) {
                return false;
            }
        }
        let fixed: Vec<_> = next
            .pages
            .iter()
            .filter(|p| !scope(next, p))
            .map(|p| p.id)
            .collect();
        if previous != following || fixed != previous {
            return false;
        }
        for q in &next.pages {
            if self.by_id(q.id).is_none()
                && (!grant("create")
                    || next.denied(role, q, "create")
                    || next.denied(role, q, "publish") && q.published
                    || !scope(next, q)
                    || !q.domain.is_empty()
                    || q.format != routes::Format::Default
                    || !q.mime.is_empty()
                    || !q.suffix.is_empty()
                    || q.cache_seconds.is_some()
                    || q.deleted
                    || (q.published && !grant("publish")))
            {
                return false;
            }
        }
        true
    }

    pub fn indicators(&self, now: u64, role: &str) -> serde_json::Value {
        let mut total = 0;
        let mut active = 0;
        let mut published = 0;
        let mut scheduled = vec![];
        for p in self.pages.iter().filter(|p| self.readable(role, p)) {
            total += 1;
            if p.deleted {
                continue;
            }
            active += 1;
            if p.published {
                published += 1;
                for (ts, start) in [(p.start, true), (p.end, false)] {
                    if ts > now {
                        scheduled.push((ts, start, p.id, &p.title))
                    }
                }
            }
        }
        scheduled.sort_unstable_by_key(|event| event.0);
        scheduled.truncate(5);
        json!({"active":active,"published":published,"total":total,"schedule":scheduled})
    }

    pub fn expires(&self, t: u64) -> u64 {
        if self.lookup.stable {
            return u64::MAX;
        }
        self.pages
            .iter()
            .flat_map(|p| [p.start, p.end])
            .filter(|v| *v > t)
            .min()
            .unwrap_or(u64::MAX)
    }

    fn context<'a>(&'a self, mut p: &'a Page) -> &'a Page {
        while p.id != 1 && p.lang.is_empty() && p.domain.is_empty() {
            p = self.by_id(p.parent).expect("validated parent");
        }
        p
    }

    // Resolve only managed references. External links are never fetched by the server.
    fn target<'a>(&'a self, mut p: &'a Page, preview: bool) -> Result<&'a Page, &'static str> {
        let mut seen = HashSet::new();
        loop {
            if !seen.insert(p.id) || seen.len() > 32 {
                return Err("Цикл ссылок или цепочка длиннее 32 ресурсов.");
            }
            if !preview && self.path(p, false).is_none() {
                return Err("Источник не опубликован.");
            }
            let id = match &p.resource {
                Resource::Document => return Ok(p),
                Resource::Static(key) => {
                    if !crate::files::valid_source(key) {
                        return Err(
                            "Укажите источник и текстовый файл, например local/pages/article.md.",
                        );
                    }
                    return Ok(p);
                }
                Resource::Weblink(s) if s.starts_with("https://") || s.starts_with("http://") => {
                    let url = s
                        .parse::<axum::http::Uri>()
                        .map_err(|_| "Некорректный адрес ссылки.")?;
                    if url.host().is_none() || s.contains('\\') || s.chars().any(|c| c.is_control())
                    {
                        return Err("Некорректный адрес ссылки.");
                    }
                    return Ok(p);
                }
                Resource::Weblink(s) | Resource::Symlink(s) => s
                    .parse::<u32>()
                    .map_err(|_| "Укажите ID ресурса или полный адрес ссылки.")?,
            };
            let next = self.by_id(id).ok_or("Ресурс с таким ID не найден.")?;
            if matches!(p.resource, Resource::Symlink(_))
                && matches!(next.resource, Resource::Weblink(_))
            {
                return Err("Зеркало не может ссылаться на перенаправление.");
            }
            p = next;
        }
    }

    pub(crate) fn check_sealed(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.element_files.is_empty() && self.webforms.is_empty(),
            "Mounted sources and live CMS forms cannot be frozen"
        );
        Ok(())
    }
    pub(crate) fn sealed_path(&self, p: &Page) -> anyhow::Result<Option<String>> {
        if !p.published || p.deleted {
            return Ok(None);
        }
        anyhow::ensure!(
            p.start == 0
                && p.end == 0
                && p.domain.is_empty()
                && matches!(p.resource, Resource::Document),
            "Unsupported schedule, domain or resource: {}",
            p.id
        );
        Ok(self.path(p, false))
    }
    pub(crate) fn account_path(&self, login: bool) -> Option<String> {
        let id = if login {
            self.community.after_login
        } else {
            self.community.after_logout
        }?;
        let mut p = self.by_id(id)?;
        if !matches!(p.resource, Resource::Document) {
            return None;
        }
        let path = self.path(p, false)?;
        loop {
            if !p.audience.is_empty() || !p.domain.is_empty() {
                return None;
            }
            if p.id == 1 {
                break;
            }
            p = self.by_id(p.parent)?
        }
        (!path.starts_with("//") && !path.contains('\\')).then_some(path)
    }
    pub(crate) fn account_chunk(&self, key: &str) -> Option<&str> {
        self.chunks
            .get(key)
            .filter(|s| {
                s.len() <= 8192 && !self.element_files.contains_key(&format!("chunks:{key}"))
            })
            .map(String::as_str)
    }
    pub(crate) fn link_audit(&self) -> serde_json::Value {
        let public = self.public_view(None);
        let routes: Vec<_> = public
            .pages
            .iter()
            .map(|p| (p.id, public.path(p, true), public.visible_url(p).is_some()))
            .collect();
        json!({"version":self.version,"routes":routes})
    }
    fn visible_url(&self, p: &Page) -> Option<String> {
        if matches!(p.resource, Resource::Symlink(_) | Resource::Weblink(_)) {
            self.target(p, false).ok()?;
        }
        self.path(p, false)
    }

    // Search reads multiple documents synchronously. Keep such installations
    // eager, including file bindings whose contents can change between requests.
    pub(crate) fn can_defer(&self) -> bool {
        self.element_files.is_empty()
            && !self
                .templates
                .values()
                .chain(self.chunks.values())
                .any(|s| s.contains("Search"))
    }
    /// Only externalize a changed (just encoded) page or one already known
    /// to be external. Legacy unchanged rows might still be entirely inline.
    pub(crate) fn release_sources(&mut self, old: &Self, origin: &Self) {
        if std::env::var("TERRA_LAZY_WRITER").as_deref() != Ok("1") || !self.can_defer() {
            return;
        }
        let mut keys = std::collections::HashMap::new();
        for p in &mut self.pages {
            if p.content.len() < 4096 || p.content.contains('\0') {
                continue;
            }
            let key = crate::store::digest(&p.content);
            if origin.deferred.get(&p.id) == Some(&key) || old.by_id(p.id) != Some(p) {
                keys.insert(p.id, key);
                p.content = Default::default()
            }
        }
        self.deferred = std::sync::Arc::new(keys);
    }
    pub async fn output(&self, p: &Page, preview: bool) -> Result<Output, &'static str> {
        self.output_query(p, preview, &lists::PublicQuery::default())
            .await
    }
    pub async fn output_query(
        &self,
        p: &Page,
        preview: bool,
        query: &lists::PublicQuery,
    ) -> Result<Output, &'static str> {
        let source = self.target(p, preview)?;
        if let Resource::Weblink(dest) = &source.resource {
            return Ok(Output::Redirect(p.redirect_status, dest.clone()));
        }
        if let Resource::Weblink(id) = &p.resource {
            let target = self
                .pages
                .iter()
                .find(|q| Some(q.id) == id.parse().ok())
                .ok_or("Нет адреса")?;
            return Ok(Output::Redirect(
                p.redirect_status,
                self.path(target, preview).ok_or("Нет адреса")?,
            ));
        }
        let file = if let Resource::Static(key) = &source.resource {
            Some(
                crate::files::source(key)
                    .await
                    .ok_or(crate::files::UNAVAILABLE)?,
            )
        } else {
            None
        };
        let file = if file.is_none()
            && let Some(key) = self.deferred.get(&source.id)
        {
            Some(
                crate::db()
                    .document_body(key)
                    .await
                    .map_err(|_| "Document storage unavailable")?,
            )
        } else {
            file.map(std::sync::Arc::<str>::from)
        };
        let presentation = if p.mirror_local { p } else { source };
        let external = self.bindings(Some(&presentation.template)).await?;
        let (body, cacheable) = self.render(
            presentation,
            p,
            file.as_deref().unwrap_or(&source.content),
            external,
            query,
        )?;
        if p.format == routes::Format::Json
            && serde_json::from_str::<serde_json::Value>(&body).is_err()
        {
            return Err("Шаблон вернул некорректный JSON.");
        }
        Ok(Output::Html {
            body,
            cacheable: file.is_none() && self.element_files.is_empty() && cacheable,
        })
    }

    fn path<'a>(&'a self, mut p: &'a Page, preview: bool) -> Option<String> {
        let suffix = if p.suffix.is_empty() {
            p.format.suffix()
        } else {
            &p.suffix
        };
        let mut parts = vec![];
        let mut domain = None;
        loop {
            if !preview
                && (!p.published || p.deleted || p.start > now() || (p.end != 0 && p.end <= now()))
            {
                return None;
            }
            if !preview
                && (p.id == 1 || !p.domain.is_empty())
                && self
                    .contexts
                    .get(&p.id.to_string())
                    .is_some_and(|c| c.disabled)
            {
                return None;
            }
            if !p.domain.is_empty() && domain.is_none() {
                domain = Some(&p.domain);
            }
            if domain.is_some() || p.id == 1 {
                break;
            }
            if parts.len() >= 32 {
                return None;
            }
            parts.push(p.slug.as_str());
            p = self.by_id(p.parent)?;
        }
        parts.reverse();
        let prefix = domain.map(|d| format!("//{d}")).unwrap_or_default();
        Some(format!("{prefix}/{}{suffix}", parts.join("/")))
    }

    pub(crate) fn comments_enabled(&self, p: &Page) -> bool {
        matches!(p.resource, Resource::Document)
            && matches!(p.format, routes::Format::Default | routes::Format::Html)
            && self
                .templates
                .get(&p.template)
                .is_some_and(|t| t.contains("[[Comments]]"))
            && !self
                .element_files
                .contains_key(&format!("templates:{}", p.template))
    }
    pub(crate) fn comment_target(&self, id: u32, host: &str) -> bool {
        let Some(p) = self.by_id(id) else {
            return false;
        };
        if !self.comments_enabled(p) {
            return false;
        }
        let Some(path) = self.visible_url(p) else {
            return false;
        };
        let prefix = format!("//{host}");
        self.find_host(path.strip_prefix(&prefix).unwrap_or(&path), host)
            .is_some_and(|p| p.id == id)
    }
    pub fn find_host(&self, path: &str, host: &str) -> Option<&Page> {
        let known = if self.lookup.routes.is_some() {
            self.lookup.domains.contains(host)
        } else {
            self.pages
                .iter()
                .any(|p| !p.domain.is_empty() && p.domain == host)
        };
        if known {
            self.find(&format!("//{host}{path}"))
        } else if self.by_id(1).is_some_and(|p| !p.domain.is_empty()) || path.starts_with("//") {
            None
        } else {
            self.find(path)
        }
    }

    pub fn find(&self, path: &str) -> Option<&Page> {
        if let Some(routes) = &self.lookup.routes {
            let p = self.by_id(*routes.get(path)?)?;
            return self.target(p, false).ok().map(|_| p);
        }
        self.pages
            .iter()
            .find(|p| self.path(p, false).as_deref() == Some(path) && self.target(p, false).is_ok())
    }

    fn validate_library(&self) -> Result<(), &'static str> {
        if self.block_library.len() > 64
            || self
                .block_library
                .values()
                .map(|b| b.data.len())
                .sum::<usize>()
                > 2_000_000
            || self.block_library.iter().any(|(name, b)| {
                name.trim().is_empty()
                    || name.len() > 128
                    || name.chars().any(char::is_control)
                    || !self.variables.get(&b.field).is_some_and(|tv| {
                        tv.kind == "blocks" && tv.rows(&b.data).is_some_and(|rows| !rows.is_empty())
                    })
            })
        {
            return Err("Проверьте библиотеку секций, типы полей и объём данных.");
        }
        Ok(())
    }

    // Only stored, single-set replacements. Required inherited model values
    // and combinations with any other edit still go through full validation.
    fn validate_library_change(&self, base: &Self) -> Result<(), &'static str> {
        if self.version != base.version
            || self.templates != base.templates
            || self.chunks != base.chunks
            || !self.same_non_library_configuration(base)
            || !self.models.is_empty()
            || self.block_library.len() != base.block_library.len()
            || self.pages.len() != base.pages.len()
        {
            return self.validate();
        }
        let mut changed = self
            .block_library
            .iter()
            .filter(|(k, v)| base.block_library.get(*k) != Some(*v));
        let Some((name, set)) = changed.next() else {
            return self.validate();
        };
        if changed.next().is_some()
            || !base
                .block_library
                .get(name)
                .is_some_and(|b| b.field == set.field)
        {
            return self.validate();
        }
        self.validate_library()?;
        let tv = &self.variables[&set.field];
        for (page, old) in self.pages.iter().zip(&base.pages) {
            if page != old {
                return self.validate();
            }
            if (tv.template.is_empty() || tv.template == page.template)
                && let Some(value) = page.fields.get(&set.field)
                && Self::uses_shared(value, name)
                && self.resolved_rows(&set.field, tv, value).is_none()
            {
                return Err("Значение поля не соответствует типу TV.");
            }
        }
        Ok(())
    }
    fn uses_shared(value: &str, name: &str) -> bool {
        serde_json::from_str::<Vec<Fields>>(value).is_ok_and(|rows| {
            rows.iter().any(|r| {
                r.get("type").is_some_and(|s| s == "@shared")
                    && r.get("name").is_some_and(|s| s == name)
            })
        })
    }
    // The base must be a validated committed snapshot. Never trust a client
    // change mask: compare every persisted field, including resource order.
    pub fn validate_change(&self, base: &Self) -> Result<(), &'static str> {
        if self.block_library != base.block_library {
            return self.validate_library_change(base);
        }
        if self.version != base.version || !self.same_elements(base) {
            return self.validate();
        }
        if self.pages.len() < base.pages.len() {
            return self.validate_purge(base);
        }
        if self.pages.len() > base.pages.len() {
            return self.validate_append(base);
        }
        let mut renamed = false;
        for (page, old) in self.pages.iter().zip(&base.pages) {
            if page == old {
                continue;
            }
            // Deleting an ancestor can invalidate inherited required model fields.
            if page.deleted != old.deleted && page.id != 1 && self.models.is_empty() {
                let mut expected = old.clone();
                expected.deleted = page.deleted;
                if &expected == page {
                    continue;
                }
            }
            if !matches!(old.resource, Resource::Document) || page.title.trim().is_empty() {
                return self.validate();
            }
            let mut expected = old.clone();
            expected.title.clone_from(&page.title);
            expected.content.clone_from(&page.content);
            expected.menu = page.menu;
            expected.seo.clone_from(&page.seo);
            if page.validate_seo().is_err() {
                return self.validate();
            }
            // Only one leaf in a previously indexed, validated graph. The old
            // parent chain stays valid, so no other path can have changed.
            if page.slug != old.slug {
                if renamed
                    || page.id != old.id
                    || page.parent != old.parent
                    || page.id == 1
                    || !old.domain.is_empty()
                    || !self.models.is_empty()
                    || !self.redirects.is_empty()
                    || page.slug.is_empty()
                    || !page
                        .slug
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                    || matches!(page.slug.as_str(), "admin" | "files" | "media" | "account")
                    || base.pages.iter().any(|q| q.parent == old.id)
                    || !base.lookup.routes.as_ref().is_some_and(|routes| {
                        base.path(page, true)
                            .is_some_and(|path| !routes.contains_key(&path))
                    })
                {
                    return self.validate();
                }
                expected.slug.clone_from(&page.slug);
                renamed = true;
            }
            if &expected != page {
                return self.validate();
            }
        }
        Ok(())
    }

    fn validate_record(&self, p: &Page, ids: &mut HashSet<u32>) -> Result<(), &'static str> {
        let name_ok = |s: &String| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        };
        if p.id == 0
            || !ids.insert(p.id)
            || p.title.trim().is_empty()
            || !self.templates.contains_key(&p.template)
        {
            return Err("Проверьте ID, заголовок и шаблон страниц.");
        }
        if !p.domain.is_empty()
            && (p.id != 1 && p.parent != 1
                || p.domain.len() > 253
                || p.domain.split('.').any(|label| {
                    label.is_empty()
                        || label.len() > 63
                        || label.starts_with('-')
                        || label.ends_with('-')
                        || !label
                            .bytes()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                }))
        {
            return Err(
                "Домен задаётся у корня или дочернего узла первого уровня, без схемы и порта.",
            );
        }
        if (p.id == 1 && p.deleted)
            || (!p.lang.is_empty() && (!name_ok(&p.lang) || p.lang.len() > 16))
            || (p.end != 0 && p.start >= p.end)
        {
            return Err("Проверьте язык, период публикации и главную страницу.");
        }
        if p.id != 1
            && (!name_ok(&p.slug)
                || (self
                    .by_id(p.parent)
                    .is_some_and(|parent| parent.id == 1 || !parent.domain.is_empty())
                    && matches!(p.slug.as_str(), "admin" | "media" | "files" | "account")))
        {
            return Err(
                "Некорректный адрес. Используйте латиницу, цифры, дефис и подчёркивание. /admin, /media, /files и /account зарезервированы.",
            );
        }
        if !p.fields.keys().all(name_ok)
            || p.fields
                .keys()
                .any(|k| matches!(k.as_str(), "title" | "pagetitle" | "content" | "url"))
        {
            return Err("Проверьте имена дополнительных полей.");
        }
        for (name, value) in &p.fields {
            if let Some(tv) = self.variables.get(name)
                && (tv.template.is_empty() || tv.template == p.template)
                && if tv.kind == "blocks" {
                    self.resolved_rows(name, tv, value).is_none()
                } else {
                    !tv.accepts(value)
                }
            {
                return Err("Значение поля не соответствует типу TV.");
            }
        }
        if p.redirect_status != 302
            && (!matches!(p.resource, Resource::Weblink(_))
                || !matches!(p.redirect_status, 301 | 307 | 308))
        {
            return Err("Недопустимый статус перенаправления.");
        }
        if p.cache_seconds.is_some_and(|s| s > 86400) {
            return Err("Время кеширования: до 86400 секунд.");
        }
        if !p.model.is_empty() {
            let Some(model) = self.models.get(&p.model) else {
                return Err("Неизвестный тип документа.");
            };
            if !matches!(p.resource, Resource::Document)
                || p.template != model.template
                || (p.published
                    && !p.deleted
                    && model.required.iter().any(|k| {
                        let v = self.tv_value(p, k, &self.variables[k]);
                        v.trim().is_empty()
                            || (matches!(
                                self.variables[k].kind.as_str(),
                                "blocks" | "gallery" | "repeater"
                            ) && self
                                .resolved_rows(k, &self.variables[k], v)
                                .is_none_or(|rows| rows.is_empty()))
                    }))
            {
                return Err("Проверьте шаблон и обязательные поля типа документа.");
            }
        }
        p.validate_seo()?;
        if p.mirror_local && !matches!(p.resource, Resource::Symlink(_)) {
            return Err("Собственное оформление доступно только зеркалам.");
        }
        self.target(p, true)?;
        Ok(())
    }

    // A subsequence of an already valid tree preserves every surviving path
    // provided there are no dangling parents or external ID constraints.
    fn validate_purge(&self, base: &Self) -> Result<(), &'static str> {
        if !self.models.is_empty()
            || !self.contexts.is_empty()
            || !self.crawlers.is_empty()
            || !self.redirects.is_empty()
            || !self.error_pages.is_empty()
            || !self.object_denials.is_empty()
            || !self.context_settings.is_empty()
            || !self.groups.is_empty()
            || !self.policies.is_empty()
        {
            return self.validate();
        }
        let mut kept = self.pages.iter().peekable();
        let mut removed = HashSet::new();
        for p in &base.pages {
            if kept.next_if(|q| *q == p).is_none() {
                if !p.deleted || p.id == 1 {
                    return self.validate();
                }
                removed.insert(p.id);
            }
        }
        let dangling = |p: &Page| {
            if removed.contains(&p.parent) {
                return true;
            }
            match &p.resource {
                Resource::Symlink(s) | Resource::Weblink(s) => {
                    s.parse::<u32>().is_ok_and(|id| removed.contains(&id))
                }
                _ => false,
            }
        };
        if kept.next().is_some() || self.pages.iter().any(dangling) {
            return self.validate();
        }
        Ok(())
    }

    fn validate_append(&self, base: &Self) -> Result<(), &'static str> {
        let Some(routes) = &base.lookup.routes else {
            return self.validate();
        };
        if !self.models.is_empty()
            || self.tree_limits()? != (None, None)
            || !self.crawlers.is_empty()
            || !self.pages.iter().zip(&base.pages).all(|(p, q)| p == q)
        {
            return self.validate();
        }
        let mut ids = HashSet::new();
        let mut paths = HashSet::new();
        for p in self.pages.iter().skip(base.pages.len()) {
            if base.by_id(p.id).is_some()
                || !p.domain.is_empty()
                || !p.audience.is_empty()
                || p.format != routes::Format::Default
                || !p.valid_response()
            {
                return self.validate();
            }
            self.validate_record(p, &mut ids)?;
            let Some(path) = self.path(p, true) else {
                return self.validate();
            };
            if routes.contains_key(&path) || !paths.insert(path) {
                return self.validate();
            }
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !self
            .pages
            .iter()
            .any(|p| p.id == 1 && p.parent == 0 && p.slug.is_empty())
        {
            return Err("Нужна главная страница.");
        }
        self.validate_customization()?;
        if self.themes.len() > 32
            || self.themes.iter().any(|(name, t)| {
                name.is_empty()
                    || name.len() > 64
                    || !name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                    || !self.templates.contains_key(t)
                    || self.element_files.contains_key(&format!("templates:{t}"))
            })
        {
            return Err("Invalid theme or missing stored template");
        }
        for (role, tools) in &self.workspaces {
            if (!matches!(role.as_str(), "admin" | "editor" | "viewer") && !self.has_role(role))
                || tools.len() > 10
                || tools.iter().collect::<HashSet<_>>().len() != tools.len()
                || tools.iter().any(|key| {
                    !matches!(
                        key.as_str(),
                        "diagnostics"
                            | "jobs"
                            | "dashboard"
                            | "downloads"
                            | "password"
                            | "drafts"
                            | "sessions"
                            | "audit"
                            | "sources"
                            | "catalogFilter"
                            | "models"
                            | "preferences"
                            | "contexts"
                            | "routes"
                            | "dictionary"
                            | "categories"
                            | "sections"
                            | "comments"
                            | "inbox"
                            | "webforms"
                            | "forms"
                            | "visitors"
                            | "packages"
                            | "files"
                            | "access"
                            | "import"
                            | "media"
                            | "trash"
                            | "history"
                            | "users"
                            | "variables"
                            | "clear"
                    )
                })
            {
                return Err("Проверьте роль и инструменты рабочего пространства.");
            }
        }
        for (role, widgets) in &self.dashboards {
            if !(matches!(role.as_str(), "editor" | "viewer") || self.has_role(role))
                || widgets.is_empty()
                || widgets.len() > 2
                || widgets.iter().collect::<HashSet<_>>().len() != widgets.len()
                || widgets
                    .iter()
                    .any(|k| !matches!(k.as_str(), "content" | "schedule"))
            {
                return Err("Проверьте роль и виджеты сводки.");
            }
        }
        let name_ok = |s: &String| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        };
        if !self
            .templates
            .keys()
            .chain(self.chunks.keys())
            .chain(self.snippets.keys())
            .chain(self.plugins.keys())
            .chain(self.settings.keys())
            .all(name_ok)
        {
            return Err("Имена элементов: латиница, цифры, дефис или подчёркивание.");
        }
        for name in self.templates.keys() {
            self.layout(name)?;
        }
        if self.dictionaries.iter().any(|(lang, entries)| {
            lang.len() > 16
                || lang.split('-').any(|part| {
                    part.is_empty()
                        || !part
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                })
                || entries.iter().any(|(k, v)| {
                    k.is_empty()
                        || k.len() > 100
                        || !k
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                        || v.len() > 16384
                })
        }) {
            return Err("Проверьте код языка, ключи и длину перевода.");
        }
        self.validate_routes()?;
        self.validate_crawlers()?;
        if self.setting_specs.len() > 256 {
            return Err("До 256 типизированных настроек.");
        }
        for (key, spec) in &self.setting_specs {
            let field = Variable {
                kind: spec.kind.clone(),
                template: String::new(),
                fallback: String::new(),
                binding: String::new(),
                output: String::new(),
                options: vec![],
            };
            if !matches!(
                spec.kind.as_str(),
                "text" | "textarea" | "color" | "number" | "checkbox" | "date" | "image"
            ) || [&spec.label, &spec.group]
                .iter()
                .any(|v| v.trim().is_empty() || v.len() > 160)
                || !self.settings.contains_key(key)
                || self
                    .settings
                    .get(key)
                    .into_iter()
                    .chain(self.context_settings.values().filter_map(|s| s.get(key)))
                    .any(|v| {
                        v.len() > 16000
                            || (spec.required && v.trim().is_empty())
                            || !field.accepts(v)
                    })
            {
                return Err("Проверьте типы и обязательные значения настроек сайта и веток.");
            }
        }
        if self.crop_presets.len() > 8
            || self.crop_presets.iter().any(|(name, [w, h])| {
                name.is_empty()
                    || name.len() > 32
                    || matches!(
                        name.as_str(),
                        "wide" | "square" | "constructor" | "prototype"
                    )
                    || !name
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                    || !(16..=1920).contains(w)
                    || !(16..=1920).contains(h)
            })
            || self.crop_presets.values().map(|[w, h]| w * h).sum::<u32>() > 4_000_000
        {
            return Err("Проверьте пресеты: до 8 размеров, 16–1920 пикселей, суммарно до 4 Мп.");
        }
        self.validate_library()?;
        if !self.community.valid()
            || self
                .community
                .sections
                .values()
                .any(|k| self.account_chunk(k).is_none())
        {
            return Err("Проверьте настройки личного кабинета");
        }
        if self.webforms.len() > 64 || self.webforms.iter().any(|(name, form)| !form.valid(name)) {
            return Err(
                "Проверьте публичные формы: заголовок, сообщение, уникальные ключи и от 1 до 16 полей.",
            );
        }
        self.validate_bindings()?;
        self.validate_category_access()?;
        for category in self.category_parents.keys() {
            if category.trim().is_empty()
                || category.chars().count() > 80
                || category.chars().any(char::is_control)
            {
                return Err("Проверьте название категории.");
            }
            let mut cursor = category;
            for _ in 0..16 {
                cursor = self
                    .category_parents
                    .get(cursor)
                    .ok_or("Родительская категория не найдена.")?;
                if cursor.is_empty() {
                    break;
                }
            }
            if !cursor.is_empty() {
                return Err("Категории: цикл или более 16 уровней.");
            }
        }
        for (reference, category) in &self.categories {
            let Some((kind, name)) = reference.split_once(':') else {
                return Err("Проверьте ссылку на элемент категории.");
            };
            let items = match kind {
                "templates" => &self.templates,
                "chunks" => &self.chunks,
                "snippets" => &self.snippets,
                "plugins" => &self.plugins,
                "settings" => &self.settings,
                _ => return Err("Неизвестный тип элемента категории."),
            };
            if !items.contains_key(name)
                || category.trim().is_empty()
                || category.chars().count() > 80
                || category.chars().any(char::is_control)
            {
                return Err("Проверьте название категории и привязанный элемент.");
            }
        }
        if self.plugins.len() > 12 || self.snippets.len() > 64 {
            return Err("Лимит: 12 плагинов и 64 сниппета");
        }
        for code in self.plugins.values().chain(self.snippets.values()) {
            render::check(code)?;
        }
        for (name, tv) in &self.variables {
            if !name_ok(name)
                || !tv.valid_binding()
                || !tv.valid_output()
                || matches!(
                    name.as_str(),
                    "url" | "content" | "title" | "pagetitle" | "id" | "lang"
                )
                || (!tv.template.is_empty() && !self.templates.contains_key(&tv.template))
                || !matches!(
                    tv.kind.as_str(),
                    "text"
                        | "number"
                        | "textarea"
                        | "select"
                        | "image"
                        | "radio"
                        | "checkbox"
                        | "multiselect"
                        | "date"
                        | "time"
                        | "color"
                        | "resource"
                        | "custom"
                        | "repeater"
                        | "gallery"
                        | "blocks"
                )
                || (tv.kind == "custom"
                    && (tv.options.len() != 2
                        || !matches!(
                            tv.options[0].as_str(),
                            "text" | "textarea" | "number" | "date"
                        )
                        || tv.options[1].is_empty()
                        || tv.options[1].len() > 48
                        || !tv.options[1]
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'_')))
                || (tv.kind == "repeater" && tv.columns().is_none())
                || (tv.kind == "gallery" && !tv.options.is_empty())
                || (tv.kind == "blocks"
                    && !tv.sections().is_some_and(|sections| {
                        sections.keys().all(|name| self.chunks.contains_key(*name))
                    }))
                || (matches!(tv.kind.as_str(), "select" | "radio" | "multiselect")
                    && tv.options.is_empty())
                || (matches!(tv.kind.as_str(), "radio" | "multiselect")
                    && (tv
                        .options
                        .iter()
                        .any(|v| v.trim().is_empty() || v.contains('|'))
                        || tv.options.iter().collect::<HashSet<_>>().len() != tv.options.len()))
                || !tv.accepts(&tv.fallback)
            {
                return Err("Проверьте имя, шаблон и значение по умолчанию у TV.");
            }
        }
        for (role, policy) in &self.policies {
            if !name_ok(role)
                || matches!(role.as_str(), "admin" | "viewer" | "editor" | "root")
                || policy.contexts.len() > self.pages.len()
                || policy.contexts.iter().collect::<HashSet<_>>().len() != policy.contexts.len()
                || policy.contexts.iter().any(|id| {
                    !self
                        .pages
                        .iter()
                        .any(|p| p.id == *id && (p.id == 1 || !p.domain.is_empty()))
                })
                || policy
                    .groups
                    .iter()
                    .any(|g| g != "*" && !self.groups.contains_key(g))
                || policy.grants.iter().any(|g| {
                    !matches!(
                        g.as_str(),
                        "edit" | "publish" | "trash" | "create" | "upload" | "read_all"
                    )
                })
            {
                return Err("Проверьте имя политики, группы и разрешения.");
            }
        }
        let mut ids = HashSet::new();
        if self.models.len() > 64
            || self.models.iter().any(|(key, m)| {
                !name_ok(key)
                    || key.len() > 64
                    || m.label.trim().is_empty()
                    || m.label.len() > 160
                    || !self.templates.contains_key(&m.template)
                    || m.handler.len() > 48
                    || !m
                        .handler
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    || m.required.len() > 32
                    || m.required.iter().any(|k| {
                        !self
                            .variables
                            .get(k)
                            .is_some_and(|tv| tv.template.is_empty() || tv.template == m.template)
                    })
            })
        {
            return Err("Проверьте типы документов, шаблоны и поля.");
        }
        let mut paths = HashSet::new();
        for p in &self.pages {
            self.validate_record(p, &mut ids)?;
            if !paths.insert(
                self.path(p, true)
                    .ok_or("Недопустимый родитель, цикл или глубина более 32.")?,
            ) {
                return Err("Этот адрес уже занят.");
            }
        }
        if self.object_denials.iter().any(|(id, m)| {
            !id.parse::<u32>()
                .is_ok_and(|v| v.to_string() == *id && ids.contains(&v))
                || m.iter().any(|(role, rules)| {
                    !matches!(role.as_str(), "editor" | "viewer") && !self.has_role(role)
                        || rules.len() > 5
                        || rules.iter().any(|s| {
                            !matches!(s.as_str(), "read" | "edit" | "create" | "publish" | "trash")
                        })
                })
        }) {
            return Err("Проверьте матрицу прав ресурсов.");
        }
        if self.context_settings.iter().any(|(id, values)| {
            !id.parse::<u32>()
                .is_ok_and(|n| n.to_string() == *id && ids.contains(&n))
                || !values.keys().all(name_ok)
        }) {
            return Err("Проверьте корни и ключи настроек контекста.");
        }
        if self
            .groups
            .iter()
            .any(|(name, roots)| !name_ok(name) || roots.iter().any(|id| !ids.contains(id)))
        {
            return Err("Проверьте имена и корни групп ресурсов.");
        }
        self.validate_tree_rules()
    }

    fn dictionary(&self, lang: &str) -> Fields {
        let mut entries = Fields::new();
        let lang = lang.to_ascii_lowercase().replace('_', "-");
        let mut locale = lang.as_str();
        loop {
            if let Some(dict) = self.dictionaries.get(locale) {
                for (k, v) in dict {
                    entries.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            let Some((base, _)) = locale.rsplit_once('-') else {
                break;
            };
            locale = base;
        }
        if let Some(dict) = self.dictionaries.get("ru") {
            for (k, v) in dict {
                entries.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        entries
    }

    fn effective_settings(&self, location: &Page) -> Fields {
        let mut settings = Fields::new();
        let mut current = Some(location);
        while let Some(p) = current {
            if let Some(values) = self.context_settings.get(&p.id.to_string()) {
                for (k, v) in values {
                    settings.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            if self.isolated(p) {
                return settings;
            }
            if p.id == 1 {
                break;
            }
            current = self.by_id(p.parent)
        }
        for (k, v) in &self.settings {
            settings.entry(k.clone()).or_insert_with(|| v.clone());
        }
        settings
    }

    fn render(
        &self,
        p: &Page,
        location: &Page,
        content: &str,
        external: Fields,
        query: &lists::PublicQuery,
    ) -> Result<(String, bool), &'static str> {
        let mut fields = p.fields.clone();
        let mut groups = BTreeMap::new();
        for (name, tv) in &self.variables {
            if tv.template.is_empty() || tv.template == p.template {
                let value = fields
                    .entry(name.clone())
                    .or_insert_with(|| self.tv_value(p, name, tv).to_owned());
                if matches!(tv.kind.as_str(), "repeater" | "gallery" | "blocks") {
                    let mut rows = self
                        .resolved_rows(name, tv, value)
                        .ok_or("Проверьте строки TV.")?;
                    for (i, row) in rows.iter_mut().enumerate() {
                        row.insert("idx".into(), (i + 1).to_string());
                        if tv.kind == "gallery" {
                            row.insert("thumb".into(), format!("{}/thumb", row["photo"]));
                        }
                    }
                    groups.insert(name.clone(), rows);
                }
                self.format_tv(tv, value);
            } else {
                fields.remove(name);
            }
        }
        fields
            .entry("heading".into())
            .or_insert_with(|| p.title.clone());
        for (name, value) in [
            ("menutitle", &p.seo.menutitle),
            ("longtitle", &p.seo.longtitle),
            ("description", &p.seo.summary),
            ("introtext", &p.seo.introtext),
        ] {
            if !value.is_empty() {
                fields.entry(name.into()).or_insert_with(|| value.clone());
            }
        }
        fields.insert("pagetitle".into(), p.title.clone());
        fields.insert("title".into(), p.title.clone());
        fields.insert("url".into(), self.path(location, true).ok_or("Нет адреса")?);
        let context = self.context(location);
        let lang = if context.lang.is_empty() {
            "ru"
        } else {
            &context.lang
        };
        fields.insert("lang".into(), lang.to_string());
        fields.insert("id".into(), p.id.to_string());
        let menu: Vec<_> = self
            .menu_pages()
            .filter(|x| self.context(x).id == context.id)
            .filter_map(|x| {
                self.visible_url(x)
                    .map(|url| json!({"title":x.menu_title(),"url":url}))
            })
            .collect();
        let mut languages = Vec::new();
        let mut alternates = String::new();
        let mut seen = std::collections::HashSet::new();
        if let Some(group) = location.fields.get("translation").filter(|s| !s.is_empty()) {
            for x in self
                .pages
                .iter()
                .filter(|x| x.fields.get("translation") == Some(group))
            {
                if let Some(path) = self.visible_url(x)
                    && let Some(url) = self.translation_url(&path, &fields["url"])
                {
                    let lang = &self.context(x).lang;
                    let code = if lang.is_empty() {
                        "ru".to_owned()
                    } else {
                        lang.to_ascii_lowercase().replace('_', "-")
                    };
                    if !x.seo.noindex && url.starts_with("http") && seen.insert(code.clone()) {
                        alternates.push_str(&format!(
                            r#"<link rel="alternate" hreflang="{}" href="{}">"#,
                            render::escape(&code),
                            render::escape(&url)
                        ));
                    }
                    languages.push(json!({"url":url,"title":code}));
                }
            }
        }
        let generated;
        let content = if let Some(model) =
            self.models.get(&p.model).filter(|m| !m.handler.is_empty())
        {
            let input = json!({"model":p.model,"id":p.id,"title":p.title,"fields":p.fields,"content":content});
            generated = crate::packages::named(&model.handler, "resource", &input.to_string())?;
            generated.as_str()
        } else {
            content
        };
        let body = match location.format {
            routes::Format::Txt | routes::Format::Json | routes::Format::Xml => content.to_owned(),
            _ => markdown(content),
        };
        let body = crate::packages::emit("content", body)?;
        let links = self.link_table();
        let (template, slots) = self.layout(&p.template)?;
        let mut data = json!({"alternates":alternates,"seo":location.metadata(),"template":template,"slots":slots,"chunks":self.chunks,"menu":menu,"languages":languages,"html":body,"fields":fields,"settings":self.effective_settings(location),"dictionary":self.dictionary(lang),"snippets":self.snippets,"plugins":self.plugins});
        for (reference, value) in external {
            let (kind, key) = reference
                .split_once(':')
                .ok_or("Invalid element reference")?;
            if kind == "templates" {
                data["template"] = json!(value)
            } else {
                data[kind][key] = json!(value)
            }
        }
        render::with_context(
            &groups,
            &data,
            &links,
            Some(lists::Listing {
                site: self,
                current: location,
                query,
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shared_page_snapshots_detach_only_on_write() {
        let site: super::Site = serde_json::from_str(include_str!("../demo.json")).unwrap();
        let mut next = site.clone();
        assert!(std::sync::Arc::ptr_eq(&site.pages[1].0, &next.pages[1].0));
        next.pages[1].title.push('!');
        assert!(std::sync::Arc::ptr_eq(&site.pages[0].0, &next.pages[0].0));
        assert_ne!(site.pages[1].title, next.pages[1].title);
        let encoded = serde_json::to_value(&next.pages[1]).unwrap();
        assert_eq!(encoded["title"], next.pages[1].title);
    }
    use super::*;
    fn demo() -> Site {
        serde_json::from_str(include_str!("../demo.json")).unwrap()
    }
    #[test]
    fn branch_validation_agrees_with_full_tree() {
        let mut base = demo();
        base.validate().unwrap();
        base.prepare_routes();
        for case in 0..11 {
            let mut next = base.clone();
            let mut p = base.pages[1].clone();
            p.id = 99;
            p.slug = "copy".into();
            match case {
                0 => p.id = 1,
                1 => p.slug = "about".into(),
                2 => p.parent = 99,
                3 => p.slug = "admin".into(),
                4 => next.pages[1].title.clear(),
                5 => p.template.clear(),
                6 => p.cache_seconds = Some(90000),
                7 => p.parent = 404,
                8 => next.pages.push(p.clone()),
                9 => p.resource = Resource::Symlink("99".into()),
                _ => {}
            }
            next.pages.push(p);
            assert_eq!(next.validate_change(&base).is_ok(), next.validate().is_ok());
        }
        for i in 0..base.pages.len() {
            let mut next = base.clone();
            next.pages[i].deleted = true;
            assert_eq!(next.validate_change(&base), next.validate());
            if next.validate().is_ok() {
                assert_eq!(base.validate_change(&next), base.validate());
                let mut purged = next.clone();
                purged.pages.remove(i);
                assert_eq!(purged.validate_change(&next), purged.validate());
            }
        }
    }
    #[test]
    fn text_validation_matches_full_validation() {
        let base = demo();
        base.validate().unwrap();
        for case in 0..7 {
            let mut next = base.clone();
            next.pages[1].content = "New content".into();
            match case {
                0 => next.pages[1].title = "Updated".into(),
                1 => next.pages[1].title = "  ".into(),
                2 => next.pages[1].parent = next.pages[1].id,
                3 => next.templates.clear(),
                4 => next.pages[2].id = 1,
                5 => next.pages[2].cache_seconds = Some(90000),
                _ => next.pages.swap(1, 2),
            }
            assert_eq!(next.validate_change(&base), next.validate());
        }
    }

    #[test]
    fn leaf_validation_agrees_with_full_tree() {
        let mut base = demo();
        base.prepare_routes();
        let i = base
            .pages
            .iter()
            .position(|p| p.parent == 1 && !base.pages.iter().any(|q| q.parent == p.id))
            .unwrap();
        for slug in ["unique-new-slug", "admin", "about", "a/b", ""] {
            let mut next = base.clone();
            next.pages[i].slug = slug.into();
            next.pages[i].menu = false;
            assert_eq!(next.validate_change(&base), next.validate());
            next.pages[i].seo.description = "x".repeat(501);
            assert_eq!(next.validate_change(&base), next.validate());
        }
    }
    #[test]
    fn published_tree() {
        let mut site = demo();
        site.validate().unwrap();
        assert!(site.find("/about").is_some());
        site.pages[0].published = false;
        assert!(site.find("/about").is_none());
    }
    #[test]
    fn trash_schedule_context() {
        let mut site = demo();
        site.pages[2].deleted = true;
        assert!(site.find("/routes/pines").is_none());
        site.pages[2].deleted = false;
        site.pages[2].start = now() + 3600;
        assert!(site.find("/routes/pines").is_none());
        site.pages[2].start = 0;
        site.pages[2].lang = "de".into();
        assert_eq!(site.context(&site.pages[3]).lang, "de");
        assert!(!markdown("<script>bad()</script>").contains("<script>"));
    }

    #[test]
    fn dictionary_fallback() {
        let mut site = demo();
        site.dictionaries = serde_json::from_value(
            json!({"ru":{"a":"ru","b":"fallback"},"en":{"a":"en","c":"base"},"en-gb":{"a":"UK"}}),
        )
        .unwrap();
        let dict = site.dictionary("EN_GB");
        assert_eq!(dict["a"], "UK");
        assert_eq!(dict["b"], "fallback");
        assert_eq!(dict["c"], "base");
        site.dictionaries
            .insert("invalid locale".into(), Fields::new());
        assert!(site.validate().is_err());
    }
    #[test]
    fn nested_settings() {
        let mut s = demo();
        s.settings.insert("brand".into(), "global".into());
        s.context_settings.insert(
            "3".into(),
            Fields::from([("brand".into(), "branch".into())]),
        );
        assert_eq!(s.effective_settings(&s.pages[3])["brand"], "branch");
        s.context_settings
            .insert("4".into(), Fields::from([("brand".into(), "".into())]));
        assert_eq!(s.effective_settings(&s.pages[3])["brand"], "");
        s.context_settings.remove("4");
        s.pages[3].parent = 1;
        assert_eq!(s.effective_settings(&s.pages[3])["brand"], "global");
        s.context_settings.insert("123".into(), Fields::new());
        assert!(s.validate().is_err());
    }
    #[test]
    fn typed_choices_and_calendars() {
        for (kind, valid, invalid) in [
            ("date", "2024-02-29", "2023-02-29"),
            ("time", "23:59", "24:00"),
            ("color", "#ab12CF", "#123"),
            ("multiselect", "A|B", "A|A"),
            ("radio", "B", "A|B"),
            ("checkbox", "1", "true"),
            ("resource", "2", "-1"),
        ] {
            let tv = Variable {
                kind: kind.into(),
                options: vec!["A".into(), "B".into()],
                template: String::new(),
                binding: String::new(),
                output: String::new(),
                fallback: String::new(),
            };
            assert!(tv.accepts(valid));
            assert!(!tv.accepts(invalid));
        }
    }

    #[test]
    fn category_tree() {
        let mut site = demo();
        site.categories
            .insert("templates:Base".into(), "Old".into());
        site.validate().unwrap();
        site.category_parents.insert("Old".into(), "Root".into());
        assert!(site.validate().is_err());
        site.category_parents.insert("Root".into(), String::new());
        site.validate().unwrap();
        let original = site.clone();
        site.category_parents.insert("Root".into(), "Old".into());
        assert!(site.validate().is_err());
        assert!(!site.same_elements(&original));
    }

    #[test]
    fn variables_and_translations() {
        let mut site = demo();
        site.templates
            .insert("Base".into(), "[[*price]] [[Languages]]".into());
        site.variables.insert(
            "price".into(),
            Variable {
                template: "Base".into(),
                kind: "number".into(),
                binding: String::new(),
                output: String::new(),
                fallback: "10".into(),
                options: vec![],
            },
        );
        for p in site.pages.iter_mut().take(2) {
            p.fields.insert("translation".into(), "home".into());
        }
        site.pages[1].lang = "en".into();
        let home = &site.pages[0];
        let html = site
            .render(
                home,
                home,
                &home.content,
                Fields::new(),
                &lists::PublicQuery::default(),
            )
            .unwrap()
            .0;
        assert!(html.starts_with("10 ") && html.contains("href=\"/about\">en"));
        site.pages[0].fields.insert("price".into(), "bad".into());
        assert!(site.validate().is_err());
    }

    #[test]
    fn domain_scopes_bound_wildcards_and_read_all() {
        let mut a = demo();
        a.pages[2].domain = "news.test".into();
        a.pages[3].lang = "fr".into();
        a.policies.insert(
            "team".into(),
            Policy {
                contexts: vec![3],
                groups: vec!["*".into()],
                grants: vec!["edit".into(), "read_all".into(), "publish".into()],
            },
        );
        a.validate().unwrap();
        assert!(!a.readable("team", &a.pages[0]));
        assert!(a.can_draft("team", 4));
        let mut b = a.clone();
        b.pages[3].parent = 1;
        assert!(!a.permits(&b, "team"));
        b.pages[2].domain.clear();
        assert!(b.validate().is_err());
    }
    #[test]
    fn domain_and_policy() {
        let mut a = demo();
        a.pages[2].domain = "news.test".into();
        a.groups.insert("news".into(), vec![3]);
        a.policies.insert(
            "writer".into(),
            Policy {
                contexts: vec![],
                groups: vec!["news".into()],
                grants: vec!["edit".into()],
            },
        );
        a.validate().unwrap();
        assert_eq!(a.find_host("/pines", "news.test").unwrap().id, 4);
        assert!(a.find_host("/routes/pines", "default.test").is_none());
        let mut b: Site = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        b.pages[3].title = "Allowed".into();
        assert!(a.permits(&b, "writer"));
        b.pages[3].published = false;
        assert!(!a.permits(&b, "writer"));
        b.pages[3].published = true;
        b.pages[0].title = "Denied".into();
        assert!(!a.permits(&b, "writer"));
    }

    #[test]
    fn resource_targets() {
        let mut site = demo();
        site.pages[1].resource = Resource::Symlink("4".into());
        site.validate().unwrap();
        assert!(site.find("/about").is_some());
        site.pages[2].published = false;
        assert!(site.find("/about").is_none());
        site.pages[3].resource = Resource::Symlink("2".into());
        assert!(site.validate().is_err());
        site.pages[1].resource = Resource::Static("local/../admin.key".into());
        assert!(site.validate().is_err());
        site.pages[1].resource = Resource::Weblink("javascript:alert(1)".into());
        site.pages[3].resource = Resource::Document;
        assert!(site.validate().is_err());
    }
    #[test]
    fn invalid_tree() {
        let mut site = demo();
        site.pages[1].parent = site.pages[1].id;
        assert!(site.validate().is_err());
    }
}
