use super::{Page, Site, Variable};

impl Variable {
    pub(super) fn valid_output(&self) -> bool {
        match self.output.as_str() {
            "" => true,
            "upper" | "lower" => {
                matches!(self.kind.as_str(), "text" | "textarea" | "select" | "radio")
            }
            "dmy" | "mdy" => self.kind == "date",
            "commas" => self.kind == "multiselect",
            "thumbnail" => self.kind == "image",
            "title" => self.kind == "resource",
            "yesno" => self.kind == "checkbox",
            _ => false,
        }
    }

    pub(super) fn valid_binding(&self) -> bool {
        match self.binding.as_str() {
            "" | "inherit" => true,
            "title" | "slug" => matches!(self.kind.as_str(), "text" | "textarea"),
            binding => {
                matches!(self.kind.as_str(), "text" | "textarea")
                    && binding.strip_prefix("setting:").is_some_and(|key| {
                        !key.is_empty()
                            && key.len() <= 96
                            && key
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                    })
            }
        }
    }
}

impl Site {
    pub(super) fn check_custom_values(&self, next: &Site) -> Result<(), &'static str> {
        let mut budget = 256;
        for (name, tv) in next.variables.iter().filter(|(_, tv)| tv.kind == "custom") {
            let changed = self.variables.get(name) != Some(tv);
            let mut check = |value: &str| -> Result<(), &'static str> {
                if budget == 0 {
                    return Err("За один раз можно проверить до 256 значений расширений.");
                }
                budget -= 1;
                if !crate::packages::named(&tv.options[1], "tv_validate", value)?.is_empty() {
                    return Err("Расширение отклонило значение TV.");
                }
                Ok(())
            };
            if changed {
                check(&tv.fallback)?
            }
            for p in &next.pages {
                if !tv.template.is_empty() && p.template != tv.template {
                    continue;
                }
                if let Some(value) = p.fields.get(name)
                    && (changed
                        || !self.by_id(p.id).is_some_and(|old| {
                            old.template == p.template && old.fields.get(name) == Some(value)
                        }))
                {
                    check(value)?
                }
            }
        }
        Ok(())
    }

    pub(super) fn format_tv(&self, tv: &Variable, value: &mut String) {
        if value.is_empty() {
            return;
        }
        if tv.kind == "resource" {
            *value = value
                .parse::<u32>()
                .ok()
                .and_then(|id| self.by_id(id))
                .and_then(|p| {
                    self.visible_url(p).map(|url| {
                        if tv.output == "title" {
                            p.title.clone()
                        } else {
                            url
                        }
                    })
                })
                .unwrap_or_default();
            return;
        }
        match tv.output.as_str() {
            "upper" => *value = value.to_uppercase(),
            "lower" => *value = value.to_lowercase(),
            "dmy" | "mdy" if super::valid_date(value) => {
                let (y, m, d) = (&value[..4], &value[5..7], &value[8..]);
                *value = if tv.output == "dmy" {
                    format!("{d}.{m}.{y}")
                } else {
                    format!("{m}/{d}/{y}")
                };
            }
            "commas" => *value = value.replace('|', ", "),
            "yesno" => *value = if value == "1" { "Да" } else { "Нет" }.to_owned(),
            "thumbnail" => value.push_str("/thumb"),
            _ => {}
        }
    }

    // Resolve in the source's publication view without copying values into revisions.
    pub(super) fn tv_value<'a>(
        &'a self,
        mut page: &'a Page,
        name: &str,
        tv: &'a Variable,
    ) -> &'a str {
        if let Some(value) = page.fields.get(name) {
            return value;
        }
        match tv.binding.as_str() {
            "title" => return &page.title,
            "slug" => return &page.slug,
            _ => {}
        }
        if let Some(key) = tv.binding.strip_prefix("setting:") {
            for _ in 0..=32 {
                if let Some(value) = self
                    .context_settings
                    .get(&page.id.to_string())
                    .and_then(|values| values.get(key))
                {
                    return value;
                }
                if self.isolated(page) {
                    return &tv.fallback;
                }
                if page.id == 1 {
                    break;
                }
                let Some(parent) = self.by_id(page.parent) else {
                    break;
                };
                page = parent;
            }
            return self.settings.get(key).unwrap_or(&tv.fallback);
        }
        if tv.binding == "inherit" {
            for _ in 0..32 {
                if page.id == 1 || !page.domain.is_empty() {
                    break;
                }
                let Some(parent) = self.by_id(page.parent) else {
                    break;
                };
                if self.visible_url(parent).is_none() {
                    break;
                }
                if (tv.template.is_empty() || tv.template == parent.template)
                    && let Some(value) = parent.fields.get(name)
                {
                    return value;
                }
                page = parent;
            }
        }
        &tv.fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inheritance_is_live_and_respects_boundaries() {
        let mut site: Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
        let tv:Variable=serde_json::from_str(r#"{"kind":"text","binding":"inherit","fallback":"default","template":"","options":[]}"#).unwrap();
        let value = |s: &Site| s.tv_value(&s.pages[3], "banner", &tv).to_string();
        site.pages[0].fields.insert("banner".into(), "root".into());
        assert_eq!(value(&site), "root");
        site.pages[2]
            .fields
            .insert("banner".into(), "section".into());
        assert_eq!(value(&site), "section");
        site.pages[3].fields.insert("banner".into(), String::new());
        assert_eq!(value(&site), "");
        site.pages[3].fields.remove("banner");
        site.pages[2].audience = vec!["staff".into()];
        assert_eq!(value(&site.public_view(None)), "default");
        assert_eq!(value(&site.public_view(Some(&["staff".into()]))), "section");
        site.pages[3].domain = "news.test".into();
        assert_eq!(value(&site), "default");
    }
}
