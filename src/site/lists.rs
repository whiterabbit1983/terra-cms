//! Resource projections use the same publication view and URL set as link tags.
mod ordering;
use super::{Page, Site};
use crate::tags::Params;
use std::collections::HashMap;

#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub(crate) struct PublicQuery {
    page: String,
    pub q: String,
    f1: String,
    f2: String,
    f3: String,
    f4: String,
    min: String,
    max: String,
    #[serde(skip)]
    pub csrf: String,
    #[serde(skip)]
    pub sealed: bool,
    #[serde(skip)]
    pub development: bool,
    #[serde(skip)]
    pub shared: bool,
    #[serde(skip)]
    pub comments: String,
}

#[derive(Clone, Copy)]
pub(crate) struct Listing<'a> {
    pub site: &'a Site,
    pub current: &'a Page,
    pub query: &'a PublicQuery,
}

enum Condition<'a> {
    Range(Option<f64>, Option<f64>),
    Choice(&'a str),
}
pub(crate) struct Catalog<'a> {
    pub form: String,
    suffix: String,
    conditions: Vec<(String, Condition<'a>)>,
}

type Result<T> = std::result::Result<T, &'static str>;

fn number(args: &Params, key: &str, default: usize, max: usize) -> Result<usize> {
    let Some(value) = args.get(key) else {
        return Ok(default);
    };
    value
        .parse()
        .ok()
        .filter(|v| *v <= max)
        .ok_or("Проверьте параметры выборки.")
}

impl<'a> Listing<'a> {
    pub(crate) fn fragments_allowed(self) -> bool {
        self.query.shared && self.site.lookup.stable && self.site.element_files.is_empty()
    }
    pub(crate) fn blocks(self, key: &str) -> bool {
        self.site
            .variables
            .get(key)
            .is_some_and(|tv| tv.kind == "blocks")
    }
    fn row(self, p: &Page, url: &str, index: usize) -> Params {
        Params::from([
            ("id".into(), p.id.to_string()),
            ("parent".into(), p.parent.to_string()),
            ("isfolder".into(), u8::from(p.seo.container).to_string()),
            ("title".into(), p.title.clone()),
            ("url".into(), url.into()),
            ("idx".into(), index.to_string()),
            ("slug".into(), p.slug.clone()),
            (
                "active".into(),
                if p.id == self.current.id { "1" } else { "0" }.into(),
            ),
        ])
    }

    pub(crate) fn navigation(
        self,
        args: &Params,
        links: &serde_json::Value,
    ) -> Result<Vec<(usize, Params)>> {
        let ctx = self.site.context(self.current);
        let parent = number(args, "parent", ctx.id as usize, u32::MAX as usize)? as u32;
        let depth = number(args, "depth", 3, 16)?;
        let mut children: HashMap<u32, Vec<&Page>> = HashMap::new();
        for p in &self.site.pages {
            if p.menu && self.site.context(p).id == ctx.id && links[p.id.to_string()].is_string() {
                children.entry(p.parent).or_default().push(p);
            }
        }
        let mut stack = vec![(parent, 0)];
        let mut result = Vec::new();
        let mut bytes = 0;
        while let Some((id, level)) = stack.pop() {
            if level > 0 {
                let Some(p) = self.site.by_id(id) else {
                    continue;
                };
                let mut row =
                    self.row(p, links[id.to_string()].as_str().unwrap(), result.len() + 1);
                row.insert("pagetitle".into(), p.title.clone());
                row.insert("title".into(), p.menu_title().into());
                row.insert("level".into(), level.to_string());
                row.insert(
                    "children".into(),
                    if children.contains_key(&id) && level < depth {
                        "1"
                    } else {
                        "0"
                    }
                    .into(),
                );
                bytes += row.values().map(String::len).sum::<usize>();
                if bytes > 2_000_000 || result.len() >= 1000 {
                    return Err("Слишком большое меню.");
                }
                result.push((level, row));
            }
            if level < depth
                && let Some(entries) = children.get(&id)
            {
                stack.extend(entries.iter().rev().map(|p| (p.id, level + 1)))
            }
        }
        Ok(result)
    }

    pub(crate) fn search(self, args: &Params, links: &serde_json::Value) -> Result<Vec<Params>> {
        if !self.site.deferred.is_empty() {
            return Err("Search requires full document sources");
        }
        let text = self.query.q.trim();
        if text.is_empty() || text.chars().count() > 128 {
            return Ok(vec![]);
        }
        let query = text.to_lowercase();
        let terms: Vec<_> = query.split_whitespace().take(9).collect();
        if terms.len() > 8 {
            return Ok(vec![]);
        }
        let limit = number(args, "limit", 20, 50)?;
        let indexed = if args.get("mode").is_some_and(|s| s == "stem") {
            let index = self
                .site
                .search_index
                .get_or_init(|| super::search::Index::build(self.site))
                .as_ref()
                .ok_or("Превышен размер поискового индекса.")?;
            Some((index, index.matches(text)))
        } else {
            None
        };
        let ctx = self.site.context(self.current).id;
        let filter = if indexed.is_none() && terms.iter().any(|t| t.len() >= 3) {
            let mask = super::search::grams::Mask::terms(&terms);
            self.site
                .lookup
                .grams
                .get_or_init(|| super::search::grams::build(self.site))
                .as_ref()
                .map(|m| (m, mask))
        } else {
            None
        };
        let mut results = vec![];
        for (i, p) in self.site.pages.iter().enumerate() {
            if filter.is_some_and(|(m, q)| !m[i].permits(q))
                || p.seo.hide_search
                || p.seo.noindex
                || !matches!(p.resource, super::Resource::Document)
                || !links[p.id.to_string()].is_string()
                || self.site.context(p).id != ctx
            {
                continue;
            }
            if let Some((index, scores)) = &indexed {
                if let Some(score) = scores.get(&p.id) {
                    results.push((std::cmp::Reverse(*score), p, index.excerpt(p.id)))
                }
                continue;
            }
            let title = p.title.to_lowercase();
            let plain = super::search::plain(&p.content);
            let body = plain.to_lowercase();
            if !terms.iter().all(|t| title.contains(t) || body.contains(t)) {
                continue;
            }
            let score = terms
                .iter()
                .map(|t| {
                    (if title.contains(t) { 20 } else { 0 }) + body.matches(t).take(10).count()
                })
                .sum::<usize>();
            results.push((
                std::cmp::Reverse(score),
                p,
                plain.chars().take(200).collect::<String>(),
            ));
        }
        results.sort_by_key(|r| r.0);
        Ok(results
            .into_iter()
            .take(limit)
            .enumerate()
            .map(|(i, (_, p, excerpt))| {
                let mut row = self.row(p, links[p.id.to_string()].as_str().unwrap(), i + 1);
                row.insert("excerpt".into(), excerpt);
                row
            })
            .collect())
    }

    pub(crate) fn trail(self, links: &serde_json::Value) -> Vec<Params> {
        let mut p = self.current;
        let mut chain = Vec::new();
        let root = self.site.context(p).id;
        while let Some(url) = links[p.id.to_string()].as_str() {
            chain.push((p, url));
            if p.id == root || chain.len() > 32 {
                break;
            }
            let Some(parent) = self.site.by_id(p.parent) else {
                break;
            };
            p = parent;
        }
        chain
            .into_iter()
            .rev()
            .enumerate()
            .map(|(i, (p, url))| self.row(p, url, i + 1))
            .collect()
    }

    pub(crate) fn catalog(self, args: &Params) -> Result<Catalog<'a>> {
        let q = self.query;
        let mut filter = Catalog {
            form: String::from("<form method=\"get\" class=\"terra-catalog\">"),
            suffix: String::new(),
            conditions: vec![],
        };
        let mut url = reqwest::Url::parse("https://example.test/").unwrap();
        let escape = crate::render::escape;
        let invalid = "Проверьте фильтры каталога.";
        let fields = args.get("filters").ok_or(invalid)?;
        let mut slot = 0;
        let mut range = false;
        for key in fields.split(',') {
            let tv = self.site.variables.get(key).ok_or(invalid)?;
            let label = self
                .site
                .setting_specs
                .get(key)
                .map(|s| s.label.as_str())
                .unwrap_or(key);
            filter
                .form
                .push_str(&format!("<fieldset><legend>{}</legend>", escape(label)));
            if tv.kind == "number" && !range {
                range = true;
                let bound = |v: &str| v.parse::<f64>().ok().filter(|n| n.is_finite());
                let (min, max) = (bound(&q.min), bound(&q.max));
                for (id, title, value) in [("min", "От", min), ("max", "До", max)] {
                    let v = value.map(|n| n.to_string()).unwrap_or_default();
                    if !v.is_empty() {
                        url.query_pairs_mut().append_pair(id, &v);
                    }
                    filter.form.push_str(&format!(r#"<label>{title}<input type="number" step="any" name="{id}" value="{v}"></label>"#));
                }
                if min.is_some() || max.is_some() {
                    filter
                        .conditions
                        .push((key.to_string(), Condition::Range(min, max)))
                }
            } else if matches!(tv.kind.as_str(), "select" | "radio" | "multiselect") && slot < 4 {
                let selected = [&q.f1, &q.f2, &q.f3, &q.f4][slot];
                slot += 1;
                let id = format!("f{slot}");
                filter.form.push_str(&format!(
                    r#"<select name="{id}"><option value="">Все</option>"#
                ));
                for value in &tv.options {
                    let option = escape(value);
                    let attr = if selected == value { " selected" } else { "" };
                    filter.form.push_str(&format!(
                        r#"<option value="{option}"{attr}>{option}</option>"#
                    ));
                }
                filter.form.push_str("</select>");
                if !selected.is_empty() && tv.options.contains(selected) {
                    url.query_pairs_mut().append_pair(&id, selected);
                    filter
                        .conditions
                        .push((key.to_string(), Condition::Choice(selected)))
                }
            } else {
                return Err(invalid);
            }
            filter.form.push_str("</fieldset>");
        }
        filter
            .form
            .push_str(r#"<button>Применить</button><a href="?">Сбросить</a></form>"#);
        if let Some(q) = url.query() {
            filter.suffix = format!("&amp;{}", escape(q))
        }
        Ok(filter)
    }

    pub(crate) fn resources(
        self,
        args: &Params,
        links: &serde_json::Value,
        catalog: Option<&Catalog<'_>>,
    ) -> Result<(Vec<Params>, String)> {
        let similar = args.get("similar");
        let relation = args
            .get("relation")
            .map(|key| {
                let tv = self
                    .site
                    .variables
                    .get(key)
                    .filter(|v| v.kind == "resource")
                    .ok_or("Expected resource TV")?;
                let incoming = match args.get("direction").map(String::as_str) {
                    None | Some("out") => false,
                    Some("in") => true,
                    _ => return Err("Expected in or out"),
                };
                let target = self.raw(self.current, key, tv).parse::<u32>().ok();
                Ok((key, tv, incoming, target))
            })
            .transpose()?;
        let parent = number(args, "parent", self.current.id as usize, u32::MAX as usize)? as u32;
        let depth = number(args, "depth", 1, 32)?;
        let limit = number(args, "limit", 10, 100)?;
        let offset = number(args, "offset", 0, usize::MAX)?;
        let folder = match args.get("isfolder").map(String::as_str) {
            Some("1") => Some(true),
            Some("0") => Some(false),
            None => None,
            _ => return Err("isfolder: 0 или 1"),
        };
        let ctx = self.site.context(self.current).id;
        let index: HashMap<_, _> = self.site.pages.iter().map(|p| (p.id, p)).collect();
        let mut pages: Vec<_> = self
            .site
            .pages
            .iter()
            .filter(|p| {
                if !links[p.id.to_string()].is_string() || self.site.context(p).id != ctx {
                    return false;
                }
                if p.seo.hide_list || folder.is_some_and(|v| v != p.seo.container) {
                    return false;
                }
                if let Some((key, tv, incoming, target)) = relation {
                    if p.id == self.current.id {
                        return false;
                    }
                    if incoming {
                        if self.raw(p, key, tv).parse::<u32>().ok() != Some(self.current.id) {
                            return false;
                        }
                    } else if target != Some(p.id) {
                        return false;
                    }
                }
                if args.get("template").is_some_and(|t| t != &p.template) {
                    return false;
                }
                if args.get("model").is_some_and(|key| key != &p.model) {
                    return false;
                }
                if let Some(catalog) = catalog {
                    for (key, condition) in &catalog.conditions {
                        let tv = &self.site.variables[key];
                        if !tv.template.is_empty() && tv.template != p.template {
                            return false;
                        }
                        let value = self.site.tv_value(p, key, tv);
                        if !match condition {
                            Condition::Range(min, max) => value.parse::<f64>().is_ok_and(|v| {
                                min.is_none_or(|n| v >= n) && max.is_none_or(|n| v <= n)
                            }),
                            Condition::Choice(item) => {
                                if tv.kind == "multiselect" {
                                    value.split('|').any(|v| v == *item)
                                } else {
                                    value == *item
                                }
                            }
                        } {
                            return false;
                        }
                    }
                }
                if let Some(name) = args.get("field") {
                    let Some(tv) = self.site.variables.get(name) else {
                        return false;
                    };
                    if !tv.template.is_empty() && tv.template != p.template
                        || args.get("equals").map(String::as_str)
                            != Some(self.site.tv_value(p, name, tv))
                    {
                        return false;
                    }
                }
                if (relation.is_some() || similar.is_some()) && !args.contains_key("parent") {
                    return true;
                }
                let mut cursor = p.parent;
                for _ in 0..depth {
                    if cursor == parent {
                        return true;
                    }
                    let Some(next) = index.get(&cursor) else {
                        break;
                    };
                    cursor = next.parent;
                }
                false
            })
            .collect();
        let mut scores = HashMap::new();
        if let Some(keys) = similar {
            let mut metrics = Vec::new();
            for key in keys.split(',') {
                if metrics.len() >= 4 || metrics.iter().any(|(k, _, _)| *k == key) {
                    return Err("Expected one to four distinct similarity TVs");
                }
                let tv = self.scalar(key)?;
                let value = self.raw(self.current, key, tv);
                metrics.push((key, tv, value));
            }
            pages.retain(|p| {
                if p.id == self.current.id || !matches!(p.resource, super::Resource::Document) {
                    return false;
                }
                let mut score = 0;
                for &(key, tv, value) in &metrics {
                    if value.is_empty() {
                        continue;
                    }
                    let other = self.raw(p, key, tv);
                    if if tv.kind == "multiselect" {
                        other
                            .split('|')
                            .any(|s| !s.is_empty() && value.split('|').any(|v| s == v))
                    } else {
                        other == value
                    } {
                        score += 1
                    }
                }
                if score == 0 {
                    return false;
                }
                scores.insert(p.id, score);
                true
            });
        }
        self.order(&mut pages, args)?;
        if similar.is_some() {
            pages.sort_by_key(|p| std::cmp::Reverse(scores[&p.id]));
        }
        let group = args
            .get("group")
            .map(|key| self.scalar(key).map(|tv| (key, tv)))
            .transpose()?;
        if let Some((key, tv)) = group {
            pages.sort_by_cached_key(|p| self.raw(p, key, tv));
        } else if args.contains_key("groupTpl") {
            return Err("Specify a grouping TV");
        }
        let mut previous = None;
        let mut pager = String::new();
        let mut start = offset;
        if args.get("paginate").is_some_and(|p| p == "1") && limit > 0 {
            let last = pages.len().saturating_sub(offset).div_ceil(limit).max(1);
            let page = self.query.page.parse::<usize>().unwrap_or(1).clamp(1, last);
            start = offset.saturating_add((page - 1) * limit);
            if last > 1 {
                pager.push_str(r#"<nav aria-label="Страницы">"#);
                let radius = number(args, "radius", 3, 6)?;
                let suffix = catalog.map_or("", |c| c.suffix.as_str());
                let arrows = args.get("arrows").is_some_and(|s| s == "1");
                if arrows && page > 1 {
                    pager.push_str(&format!(
                        r#"<a rel="prev" href="?page={}{suffix}">←</a> "#,
                        page - 1
                    ))
                }
                for i in page.saturating_sub(radius).max(1)..=last.min(page + radius) {
                    if i == page {
                        pager.push_str(&format!(r#"<strong aria-current="page">{i}</strong> "#))
                    } else {
                        pager.push_str(&format!(r#"<a href="?page={i}{suffix}">{i}</a> "#))
                    }
                }
                if arrows && page < last {
                    pager.push_str(&format!(
                        r#"<a rel="next" href="?page={}{suffix}">→</a>"#,
                        page + 1
                    ))
                }
                pager.push_str("</nav>");
            }
        }
        let mut result = Vec::new();
        let mut bytes = 0;
        for (i, p) in pages.into_iter().skip(start).take(limit).enumerate() {
            let mut row = self.row(p, links[p.id.to_string()].as_str().unwrap(), start + i + 1);
            if let Some((key, tv)) = group {
                let label = self.raw(p, key, tv);
                row.insert("group".into(), label.into());
                row.insert(
                    "group_first".into(),
                    u8::from(previous != Some(label)).to_string(),
                );
                previous = Some(label);
            }
            if let Some(score) = scores.get(&p.id) {
                row.insert("score".into(), score.to_string());
            }
            if let Some(include) = args.get("include") {
                for key in include.split(',').take(16) {
                    if let Some(tv) = self.site.variables.get(key)
                        && (tv.template.is_empty() || tv.template == p.template)
                    {
                        let mut v = self.site.tv_value(p, key, tv).to_owned();
                        self.site.format_tv(tv, &mut v);
                        row.insert(format!("tv_{key}"), v);
                    }
                }
            }
            bytes += row.values().map(String::len).sum::<usize>();
            if bytes > 2_000_000 {
                return Err("Слишком большая выборка.");
            }
            result.push(row);
        }
        Ok((result, pager))
    }
}
