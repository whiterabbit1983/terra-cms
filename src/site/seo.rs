use super::Page;
use crate::render::escape;
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, PartialEq, Clone)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Seo {
    title: String,
    description: String,
    canonical: String,
    image: String,
    pub(super) noindex: bool,
    nofollow: bool,
}

impl Page {
    pub(super) fn validate_seo(&self) -> Result<(), &'static str> {
        let s = &self.seo;
        let url = |value: &str| {
            value.is_empty()
                || (value.len() <= 2048
                    && reqwest::Url::parse(value).is_ok_and(|u| {
                        matches!(u.scheme(), "http" | "https")
                            && u.has_host()
                            && u.username().is_empty()
                            && u.password().is_none()
                            && u.fragment().is_none()
                    }))
        };
        if !url(&s.image)
            || !url(&s.canonical)
            || s.title.chars().count() > 180
            || s.description.chars().count() > 500
        {
            return Err(
                "Проверьте SEO: заголовок до 180 символов, описание до 500 и полные адреса HTTP(S) без фрагмента.",
            );
        }
        Ok(())
    }
    pub(super) fn metadata(&self) -> String {
        let s = &self.seo;
        let title = escape(if s.title.is_empty() {
            &self.title
        } else {
            &s.title
        });
        let mut html =
            format!(r#"<title>{title}</title><meta property="og:title" content="{title}">"#);
        if !s.description.is_empty() {
            let description = escape(&s.description);
            html.push_str(&format!(r#"<meta name="description" content="{description}"><meta property="og:description" content="{description}">"#))
        }
        if !s.canonical.is_empty() {
            let canonical = escape(&s.canonical);
            html.push_str(&format!(r#"<link rel="canonical" href="{canonical}"><meta property="og:url" content="{canonical}">"#))
        }
        if !s.image.is_empty() {
            html.push_str(&format!(
                r#"<meta property="og:image" content="{}">"#,
                escape(&s.image)
            ))
        }
        if s.noindex || s.nofollow {
            let index = if s.noindex { "noindex" } else { "index" };
            let follow = if s.nofollow { "nofollow" } else { "follow" };
            html.push_str(&format!(
                r#"<meta name="robots" content="{index},{follow}">"#
            ));
        }
        html
    }
}
