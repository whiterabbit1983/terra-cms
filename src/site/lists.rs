//! Resource projections use the same publication view and URL set as link tags.
use super::{Page, Site};
use crate::tags::Params;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub(crate) struct Listing<'a> {
    pub site: &'a Site,
    pub current: &'a Page,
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

    pub(crate) fn resources(self, args: &Params, links: &serde_json::Value) -> Result<Vec<Params>> {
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
        let mut result = Vec::new();
        let mut bytes = 0;
        for (i, p) in pages.into_iter().skip(offset).take(limit).enumerate() {
            let mut row = self.row(p, links[p.id.to_string()].as_str().unwrap(), offset + i + 1);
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
        Ok(result)
    }
}
