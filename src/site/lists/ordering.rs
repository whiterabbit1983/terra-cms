use super::{Listing, Page, Params, Result};
use crate::site::Variable;

impl<'a> Listing<'a> {
    pub(super) fn scalar(self, key: &str) -> Result<&'a Variable> {
        self.site
            .variables
            .get(key)
            .filter(|v| {
                matches!(
                    v.kind.as_str(),
                    "text"
                        | "number"
                        | "date"
                        | "time"
                        | "select"
                        | "radio"
                        | "checkbox"
                        | "multiselect"
                )
            })
            .ok_or("Expected scalar TV")
    }
    pub(super) fn raw(self, p: &'a Page, key: &str, tv: &'a Variable) -> &'a str {
        if tv.template.is_empty() || tv.template == p.template {
            self.site.tv_value(p, key, tv)
        } else {
            ""
        }
    }
    pub(super) fn order(self, pages: &mut [&'a Page], args: &Params) -> Result<()> {
        let sort = args.get("sort").map(String::as_str).unwrap_or("tree");
        let reverse = args.get("order").is_some_and(|o| o == "desc");
        if sort == "tree" {
            if reverse {
                pages.reverse()
            }
            return Ok(());
        }
        let keys: Vec<_> = sort.split(',').take(5).collect();
        if keys.len() > 4 {
            return Err("Up to four sort keys");
        }
        // Stable passes from the least significant key. Preserve the legacy
        // descending tie order for a single key with order=desc.
        for field in keys.iter().rev() {
            let key = field.strip_prefix('-').unwrap_or(field);
            let tv = key
                .strip_prefix("tv.")
                .map(|k| self.scalar(k).map(|v| (k, v)))
                .transpose()?;
            if tv.is_none() && !matches!(key, "id" | "title" | "slug") {
                return Err("Проверьте сортировку выборки.");
            }
            if field.starts_with('-') {
                pages.reverse()
            }
            if let Some((k, v)) = tv {
                if v.kind == "number" {
                    // Parse once per candidate, not on both sides of each comparison.
                    let mut rows: Vec<_> = pages
                        .iter()
                        .map(|&p| {
                            (
                                p,
                                self.raw(p, k, v)
                                    .parse::<f64>()
                                    .ok()
                                    .filter(|n| n.is_finite()),
                            )
                        })
                        .collect();
                    rows.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
                    for (page, (sorted, _)) in pages.iter_mut().zip(rows) {
                        *page = sorted
                    }
                } else {
                    pages.sort_by_cached_key(|p| self.raw(p, k, v));
                }
            } else {
                pages.sort_by(|a, b| match key {
                    "id" => a.id.cmp(&b.id),
                    "title" => a.title.cmp(&b.title),
                    _ => a.slug.cmp(&b.slug),
                })
            }
            if field.starts_with('-') {
                pages.reverse()
            }
        }
        if reverse {
            pages.reverse()
        }
        Ok(())
    }
}
