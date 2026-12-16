//! Optional site-wide limits. Count trash as well as live children: restoring
//! an already validated branch cannot exceed the configured capacity.
use super::{Page, Site};
use std::collections::HashMap;

impl Site {
    pub(super) fn tree_limits(&self) -> Result<(Option<usize>, Option<usize>), &'static str> {
        let limit = |key: &str, max| -> Result<Option<usize>, &'static str> {
            let Some(value) = self.settings.get(key) else {
                return Ok(None);
            };
            match value.parse::<usize>() {
                Ok(n) if (1..=max).contains(&n) => Ok(Some(n)),
                _ => Err("Проверьте ограничения дерева: глубина 1–32, число детей 1–1000000."),
            }
        };
        Ok((
            limit("tree_max_depth", 32)?,
            limit("tree_max_children", 1_000_000)?,
        ))
    }

    fn depth(&self, page: &Page) -> usize {
        let mut depth = 0;
        let mut id = page.id;
        while id != 1 && depth <= 32 {
            let Some(p) = self.by_id(id) else {
                return usize::MAX;
            };
            id = p.parent;
            depth += 1;
        }
        depth
    }

    pub(super) fn validate_tree_rules(&self) -> Result<(), &'static str> {
        for (key, template) in &self.settings {
            if let Some(kind) = key.strip_prefix("tree_child_")
                && (!self.templates.contains_key(template)
                    || !(matches!(kind, "document" | "static" | "symlink" | "weblink")
                        || kind
                            .strip_prefix("model_")
                            .is_some_and(|model| self.models.contains_key(model))))
            {
                return Err("Проверьте тип родителя и шаблон дочерней страницы.");
            }
        }
        let (depth, children) = self.tree_limits()?;
        if depth.is_none() && children.is_none() {
            return Ok(());
        }
        let mut counts = HashMap::<u32, usize>::new();
        for p in &self.pages {
            if depth.is_some_and(|max| self.depth(p) > max) {
                return Err("Превышена настроенная глубина дерева.");
            }
            if let Some(max) = children {
                let n = counts.entry(p.parent).or_default();
                *n += 1;
                if *n > max {
                    return Err("Превышено допустимое число дочерних страниц.");
                }
            }
        }
        Ok(())
    }

    pub(super) fn can_add_child(&self, p: &Page) -> bool {
        self.tree_limits().is_ok_and(|(depth, children)| {
            depth.is_none_or(|n| self.depth(p) < n)
                && children
                    .is_none_or(|n| self.pages.iter().filter(|q| q.parent == p.id).count() < n)
        })
    }
}

#[test]
fn limits_include_deleted_children() {
    let mut site: Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
    site.settings.insert("tree_max_depth".into(), "1".into());
    assert!(site.validate().is_err());
    site.settings.insert("tree_max_depth".into(), "2".into());
    site.settings.insert("tree_max_children".into(), "3".into());
    site.settings
        .insert("tree_child_document".into(), "Base".into());
    site.validate().unwrap();
    site.prepare_routes();
    let mut next = site.clone();
    let mut p = site.pages[3].clone();
    p.id = 99;
    p.parent = 4;
    p.deleted = true;
    next.pages.push(p);
    assert!(next.validate_change(&site).is_err());
    let mut invalid = site.clone();
    invalid
        .settings
        .insert("tree_child_document".into(), "missing".into());
    assert!(invalid.validate().is_err());
    let mut crowded = site.clone();
    crowded
        .settings
        .insert("tree_max_children".into(), "1".into());
    assert!(crowded.validate().is_err());
    assert!(!site.can_add_child(&site.pages[3]));
}
