use super::{Page, Site, Variable};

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
