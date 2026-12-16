use super::{Fields, Page, Resource, Site};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Form {
    hidden: Vec<String>,
    labels: Fields,
    defaults: Fields,
    required: Vec<String>,
    layout: BTreeMap<String, Placement>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    core: Vec<String>,
    menu: bool,
    content: String,
}

#[derive(Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct Placement {
    tab: String,
    label: String,
    order: u16,
}

pub fn valid_groups(groups: &[String], wildcard: bool) -> bool {
    groups.len() <= 32
        && groups.iter().all(|g| {
            (wildcard && g == "*")
                || (!g.is_empty()
                    && g.chars().count() <= 48
                    && g.chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')))
        })
}

impl Site {
    pub(super) fn validate_customization(&self) -> Result<(), &'static str> {
        if self.pages.iter().any(|p| !valid_groups(&p.audience, true)) {
            return Err("Проверьте группы посетителей: буквы, цифры, дефис или подчёркивание.");
        }
        for (key, f) in &self.forms {
            let key = key
                .strip_prefix("create/")
                .or_else(|| key.strip_prefix("update/"))
                .unwrap_or(key);
            let (role, template) = key.split_once(':').unwrap_or((key, ""));
            if !(role == "editor" || self.has_role(role))
                || (!template.is_empty() && !self.templates.contains_key(template))
            {
                return Err("Проверьте политику и шаблон формы.");
            }
            if f.core.len() > 6
                || f.core.iter().collect::<HashSet<_>>().len() != f.core.len()
                || f.core.iter().any(|key| {
                    !matches!(
                        key.as_str(),
                        "title" | "template" | "parent" | "slug" | "published" | "menu"
                    )
                })
            {
                return Err("Проверьте порядок основных полей формы.");
            }
            if f.layout.iter().any(|(key, v)| {
                !self.variables.get(key).is_some_and(|tv| {
                    template.is_empty() || tv.template.is_empty() || tv.template == template
                }) || v.tab.chars().count() > 48
                    || v.label.chars().count() > 80
                    || v.tab.trim() != v.tab
                    || v.label.trim() != v.label
                    || v.tab.chars().chain(v.label.chars()).any(char::is_control)
            }) {
                return Err("Проверьте вкладки, подписи и привязку полей формы.");
            }
            if f.hidden.iter().any(|k| {
                !matches!(
                    k.as_str(),
                    "published"
                        | "menu"
                        | "slug"
                        | "parent"
                        | "template"
                        | "lang"
                        | "resource"
                        | "seo"
                        | "schedule"
                        | "custom"
                ) && !k
                    .strip_prefix("tv:")
                    .is_some_and(|tv| self.variables.contains_key(tv))
            }) || f
                .labels
                .iter()
                .any(|(k, v)| !matches!(k.as_str(), "title" | "content") || v.chars().count() > 80)
                || f.required.iter().any(|k| {
                    !self.variables.contains_key(k) || f.hidden.contains(&format!("tv:{k}"))
                })
                || f.defaults
                    .iter()
                    .any(|(k, v)| !self.variables.get(k).is_some_and(|tv| tv.accepts(v)))
            {
                return Err("Проверьте поля формы, значения по умолчанию и обязательные TV.");
            }
        }
        Ok(())
    }

    fn form(&self, role: &str, p: &Page, creating: bool) -> Option<&Form> {
        let action = if creating { "create" } else { "update" };
        self.forms
            .get(&format!("{action}/{role}:{}", p.template))
            .or_else(|| self.forms.get(&format!("{action}/{role}")))
            .or_else(|| self.forms.get(&format!("{role}:{}", p.template)))
            .or_else(|| self.forms.get(role))
    }

    pub fn check_forms(&self, next: &Site, role: &str) -> Result<(), &'static str> {
        self.check_form_rows(next, role, &next.pages)
    }
    pub(super) fn check_form_rows<'a>(
        &self,
        next: &Site,
        role: &str,
        rows: impl IntoIterator<Item = &'a Page>,
    ) -> Result<(), &'static str> {
        for q in rows {
            let prev = self.by_id(q.id);
            if prev == Some(q) {
                continue;
            }
            // Changing templates must not bypass the source form's locks.
            for form in [
                prev.and_then(|p| self.form(role, p, false)),
                self.form(role, q, prev.is_none()),
            ]
            .into_iter()
            .flatten()
            {
                for name in &form.hidden {
                    let changed = match name.as_str() {
                        "seo" => prev.map_or(q.seo != Default::default(), |p| q.seo != p.seo),
                        "menu" => q.menu != prev.map(|p| p.menu).unwrap_or(form.menu),
                        "published" => q.published != prev.is_some_and(|p| p.published),
                        "lang" => q.lang != prev.map(|p| p.lang.as_str()).unwrap_or(""),
                        "schedule" => {
                            (q.start, q.end) != prev.map(|p| (p.start, p.end)).unwrap_or_default()
                        }
                        "resource" => prev.map_or(q.resource != Resource::Document, |p| {
                            q.resource != p.resource
                                || q.mirror_local != p.mirror_local
                                || p.redirect_status != q.redirect_status
                        }),
                        "slug" => prev.is_some_and(|p| p.slug != q.slug),
                        "parent" => prev.is_some_and(|p| p.parent != q.parent),
                        "template" => prev.is_some_and(|p| p.template != q.template),
                        "custom" => q
                            .fields
                            .keys()
                            .chain(prev.into_iter().flat_map(|p| p.fields.keys()))
                            .any(|key| {
                                !self.variables.contains_key(key)
                                    && q.fields.get(key) != prev.and_then(|p| p.fields.get(key))
                            }),
                        _ => name.strip_prefix("tv:").is_some_and(|key| {
                            let expected = prev
                                .map(|p| p.fields.get(key))
                                .unwrap_or_else(|| form.defaults.get(key));
                            q.fields.get(key) != expected
                        }),
                    };
                    if changed {
                        return Err("Это поле заблокировано настройками формы.");
                    }
                }
            }
            if q.published
                && !q.deleted
                && let Some(f) = self.form(role, q, prev.is_none())
            {
                for k in &f.required {
                    let tv = &self.variables[k];
                    if (tv.template.is_empty() || tv.template == q.template) && {
                        let value = next.tv_value(q, k, tv);
                        value.trim().is_empty()
                            || tv.kind == "checkbox" && value != "1"
                            || matches!(tv.kind.as_str(), "repeater" | "gallery")
                                && tv.rows(value).is_none_or(|rows| {
                                    rows.is_empty()
                                        || rows
                                            .iter()
                                            .all(|r| r.values().all(|v| v.trim().is_empty()))
                                })
                    } {
                        return Err("Заполните обязательные поля TV перед публикацией.");
                    }
                }
            }
        }
        Ok(())
    }

    fn boundaries(&self) -> BTreeMap<u32, Vec<u32>> {
        let by_id: BTreeMap<_, _> = self.pages.iter().map(|p| (p.id, p)).collect();
        self.pages
            .iter()
            .map(|p| {
                let mut boundaries = vec![];
                let mut current = Some(p);
                while let Some(node) = current {
                    if !node.audience.is_empty() {
                        boundaries.push(node.id)
                    }
                    current = by_id.get(&node.parent).copied();
                }
                (p.id, boundaries)
            })
            .collect()
    }

    pub(super) fn preserves_boundaries(&self, next: &Site) -> bool {
        if self.pages.iter().all(|p| p.audience.is_empty()) {
            return next.pages.iter().all(|p| p.audience.is_empty());
        }
        let before = self.boundaries();
        let after = next.boundaries();
        next.pages.iter().all(|q| match self.by_id(q.id) {
            Some(p) => p.audience == q.audience && before[&p.id] == after[&q.id],
            None => q.audience.is_empty(),
        })
    }

    /// Build a request-local publication view. The normal publication checks then
    /// cover menus, translation links, redirects and every hop of a mirror.
    pub fn public_view(&self, groups: Option<&[String]>) -> Cow<'_, Site> {
        if self.lookup.stable {
            return Cow::Borrowed(self);
        }
        let denied: HashSet<_> = self
            .pages
            .iter()
            .filter(|p| {
                !p.audience.is_empty()
                    && !groups.is_some_and(|groups| {
                        p.audience.iter().any(|g| g == "*" || groups.contains(g))
                    })
            })
            .map(|p| p.id)
            .collect();
        if denied.is_empty() {
            return Cow::Borrowed(self);
        }
        let rules = self.boundaries();
        let mut view = self.clone();
        view.lookup.grams.clone_from(&self.lookup.grams);
        for p in &mut view.pages {
            if rules[&p.id].iter().any(|id| denied.contains(id)) {
                p.published = false
            }
        }
        Cow::Owned(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Site {
        serde_json::from_str(include_str!("../../demo.json")).unwrap()
    }
    #[test]
    fn inherited_rules_apply_to_aliases_and_domains() {
        let mut site = demo();
        site.pages[2].audience = vec!["staff".into()];
        site.pages[3].audience = vec!["paid".into()];
        site.pages[1].resource = Resource::Symlink("4".into());
        site.pages[2].domain = "news.test".into();
        site.validate().unwrap();
        assert!(site.public_view(None).find("/about").is_none());
        assert!(
            site.public_view(Some(&["paid".into()]))
                .find_host("/pines", "news.test")
                .is_none()
        );
        assert!(
            site.public_view(Some(&["paid".into(), "staff".into()]))
                .find("/about")
                .is_some()
        );
        let mut moved = site.clone();
        moved.pages[3].parent = 1;
        assert!(!site.permits(&moved, "editor"));
    }
    #[test]
    fn profiles_follow_committed_identity() {
        let mut site = demo();
        site.forms.insert("editor:Base".into(), Form::default());
        site.forms.insert(
            "create/editor".into(),
            Form {
                hidden: vec!["published".into()],
                ..Default::default()
            },
        );
        site.forms.insert(
            "update/editor:Base".into(),
            Form {
                hidden: vec!["menu".into()],
                ..Default::default()
            },
        );
        let mut next = site.clone();
        let mut page = site.pages[1].clone();
        page.id = 100;
        page.slug = "draft".into();
        page.published = true;
        next.pages.push(page);
        assert!(site.check_forms(&next, "editor").is_err());
        next.pages.last_mut().unwrap().published = false;
        assert!(site.check_forms(&next, "editor").is_ok());
        let mut edit = next.clone();
        let p = edit.pages.last_mut().unwrap();
        p.menu = !p.menu;
        assert!(next.check_forms(&edit, "editor").is_err());
    }
    #[test]
    fn changing_template_does_not_unlock_fields() {
        let mut site = demo();
        site.templates.insert("Other".into(), "".into());
        site.forms.insert(
            "editor:Base".into(),
            Form {
                hidden: vec!["menu".into()],
                ..Default::default()
            },
        );
        let mut copy = site.clone();
        copy.pages[0].template = "Other".into();
        copy.pages[0].menu = !copy.pages[0].menu;
        assert!(site.check_forms(&copy, "editor").is_err());
    }
}
