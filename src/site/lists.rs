//! Resource projections use the same publication view and URL set as link tags.
use super::{Page, Site};
use crate::tags::Params;
use std::collections::HashMap;

#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub(crate) struct PublicQuery {
    page: String,
    pub q: String,
    #[serde(skip)]
    pub csrf: String,
}

#[derive(Clone, Copy)]
pub(crate) struct Listing<'a> {
    pub site: &'a Site,
    pub current: &'a Page,
    pub query: &'a PublicQuery,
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
                let Some(p) = self.site.pages.iter().find(|p| p.id == id) else {
                    continue;
                };
                let mut row =
                    self.row(p, links[id.to_string()].as_str().unwrap(), result.len() + 1);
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
        let mut results = vec![];
        for p in &self.site.pages {
            if p.seo.noindex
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
            let Some(parent) = self.site.pages.iter().find(|q| q.id == p.parent) else {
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

    pub(crate) fn resources(
        self,
        args: &Params,
        links: &serde_json::Value,
    ) -> Result<(Vec<Params>, String)> {
        let parent = number(args, "parent", self.current.id as usize, u32::MAX as usize)? as u32;
        let depth = number(args, "depth", 1, 32)?;
        let limit = number(args, "limit", 10, 100)?;
        let offset = number(args, "offset", 0, usize::MAX)?;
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
                if args.get("template").is_some_and(|t| t != &p.template) {
                    return false;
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
        match args.get("sort").map(String::as_str).unwrap_or("tree") {
            "id" => pages.sort_by_key(|p| p.id),
            "title" => pages.sort_by(|a, b| a.title.cmp(&b.title)),
            "tree" => {}
            _ => return Err("Проверьте сортировку выборки."),
        }
        if args.get("order").is_some_and(|o| o == "desc") {
            pages.reverse()
        }
        let mut pager = String::new();
        let mut start = offset;
        if args.get("paginate").is_some_and(|p| p == "1") && limit > 0 {
            let last = pages.len().saturating_sub(offset).div_ceil(limit).max(1);
            let page = self.query.page.parse::<usize>().unwrap_or(1).clamp(1, last);
            start = offset.saturating_add((page - 1) * limit);
            if last > 1 {
                pager.push_str(r#"<nav aria-label="Страницы">"#);
                for i in page.saturating_sub(3).max(1)..=last.min(page + 3) {
                    if i == page {
                        pager.push_str(&format!(r#"<strong aria-current="page">{i}</strong> "#))
                    } else {
                        pager.push_str(&format!(r#"<a href="?page={i}">{i}</a> "#))
                    }
                }
                pager.push_str("</nav>");
            }
        }
        let mut result = Vec::new();
        let mut bytes = 0;
        for (i, p) in pages.into_iter().skip(start).take(limit).enumerate() {
            let mut row = self.row(p, links[p.id.to_string()].as_str().unwrap(), start + i + 1);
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
