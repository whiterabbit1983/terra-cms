use super::{Page, Site, Variable};

impl Variable {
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
                if page.id == 1 {
                    break;
                }
                let Some(parent) = self.pages.iter().find(|q| q.id == page.parent) else {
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
                let Some(parent) = self.pages.iter().find(|q| q.id == page.parent) else {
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
