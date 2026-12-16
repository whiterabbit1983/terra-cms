use super::{Page, Resource, Site};

#[derive(Serialize, Deserialize, PartialEq, Clone)]
pub(super) struct Crawler {
    origin: String,
    robots: String,
}

impl Site {
    pub(super) fn translation_url(&self, path: &str, local: &str) -> Option<String> {
        if let Some(remote) = path.strip_prefix("//") {
            let (host, tail) = remote.split_once('/')?;
            let config = self.crawlers.values().find(|c| {
                reqwest::Url::parse(&c.origin).is_ok_and(|url| url.host_str() == Some(host))
            });
            return Some(config.map_or_else(|| path.into(), |c| format!("{}/{tail}", c.origin)));
        }
        match self.crawlers.get("1") {
            Some(c) => Some(format!("{}{path}", c.origin)),
            None if local.starts_with("//") => None,
            None => Some(path.into()),
        }
    }

    pub(super) fn validate_crawlers(&self) -> Result<(), &'static str> {
        let mut hosts = std::collections::HashSet::new();
        for (id, config) in &self.crawlers {
            let Some(root) = self
                .pages
                .iter()
                .find(|p| p.id.to_string() == *id && (p.id == 1 || !p.domain.is_empty()))
            else {
                return Err("Выберите корень домена.");
            };
            let u = reqwest::Url::parse(&config.origin)
                .map_err(|_| "Нужен адрес сайта с протоколом.")?;
            let host = u.host_str().ok_or("Укажите домен.")?;
            if !matches!(u.scheme(), "http" | "https")
                || config.origin != u.origin().ascii_serialization()
                || (!root.domain.is_empty() && host != root.domain)
                || self
                    .pages
                    .iter()
                    .any(|p| p.domain == host && p.id != root.id)
                || !hosts.insert(host.to_owned())
                || config.robots.len() > 16000
                || config.robots.contains('\0')
            {
                return Err("Проверьте домен без пути и размер robots.txt (до 16 КБ).");
            }
            for path in ["/sitemap.xml", "/robots.txt"] {
                let full = if root.domain.is_empty() {
                    path.to_owned()
                } else {
                    format!("//{host}{path}")
                };
                if self.redirects.contains_key(path)
                    || self
                        .pages
                        .iter()
                        .any(|p| self.path(p, true).as_deref() == Some(&full))
                {
                    return Err("Адрес карты сайта или robots.txt уже занят.");
                }
            }
        }
        Ok(())
    }

    pub(crate) fn crawler(&self, host: &str, path: &str) -> Option<axum::response::Response> {
        use axum::response::IntoResponse;
        let (id, config) = self.crawlers.iter().find(|(_, c)| {
            reqwest::Url::parse(&c.origin).is_ok_and(|u| u.host_str() == Some(host))
        })?;
        let root = self.pages.iter().find(|p| p.id.to_string() == *id)?;
        let view = self.public_view(None);
        if view.find_host("/", host).is_none() {
            return Some(axum::http::StatusCode::NOT_FOUND.into_response());
        }
        let (mime, body) = if path == "/robots.txt" {
            (
                "text/plain; charset=utf-8",
                format!(
                    "{}\nSitemap: {}/sitemap.xml\n",
                    config.robots.trim_end(),
                    config.origin
                ),
            )
        } else {
            let mut xml = String::from(
                r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
            );
            let mut count = 0;
            let prefix = if root.domain.is_empty() {
                String::new()
            } else {
                format!("//{host}")
            };
            for p in &view.pages {
                if p.seo.omit_sitemap || p.seo.noindex || matches!(p.resource, Resource::Weblink(_))
                {
                    continue;
                }
                let Some(url) = view.visible_url(p) else {
                    continue;
                };
                let Some(local) = url
                    .strip_prefix(&prefix)
                    .filter(|s| s.starts_with('/') && !s.starts_with("//"))
                else {
                    continue;
                };
                count += 1;
                let mut entry = format!(
                    "<url><loc>{}{}</loc>",
                    escape(&config.origin),
                    escape(local)
                );
                for (key, value) in [
                    ("lastmod", &p.seo.lastmod),
                    ("changefreq", &p.seo.changefreq),
                    ("priority", &p.seo.priority),
                ] {
                    if !value.is_empty() {
                        entry.push_str(&format!("<{key}>{}</{key}>", escape(value)))
                    }
                }
                entry.push_str("</url>");
                if count > 50000 || xml.len() + entry.len() + 9 > 50_000_000 {
                    return Some(axum::http::StatusCode::INSUFFICIENT_STORAGE.into_response());
                }
                xml.push_str(&entry);
            }
            xml.push_str("</urlset>");
            ("application/xml; charset=utf-8", xml)
        };
        Some(
            (
                [
                    ("content-type", mime),
                    ("cache-control", "no-store"),
                    ("x-content-type-options", "nosniff"),
                ],
                body,
            )
                .into_response(),
        )
    }
}
use crate::render::escape;
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, PartialEq, Clone)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Seo {
    #[serde(skip_serializing_if = "String::is_empty")]
    lastmod: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    changefreq: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    priority: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) omit_sitemap: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    schema_type: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    social_title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    social_description: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    og_type: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    card: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    image_alt: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) hide_search: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) hide_list: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) container: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(super) menutitle: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(super) longtitle: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(super) summary: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(super) introtext: String,
    pub(super) title: String,
    pub(super) description: String,
    canonical: String,
    image: String,
    pub(super) noindex: bool,
    nofollow: bool,
}

impl Page {
    pub(super) fn menu_title(&self) -> &str {
        if self.seo.menutitle.trim().is_empty() {
            &self.title
        } else {
            &self.seo.menutitle
        }
    }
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
        if !matches!(
            s.schema_type.as_str(),
            "" | "WebPage"
                | "Article"
                | "NewsArticle"
                | "BlogPosting"
                | "AboutPage"
                | "ContactPage"
        ) {
            return Err("Проверьте тип Schema.org.");
        }
        if !matches!(
            s.changefreq.as_str(),
            "" | "always" | "hourly" | "daily" | "weekly" | "monthly" | "yearly" | "never"
        ) || !s.priority.is_empty()
            && !matches!(
                s.priority.as_bytes(),
                [b'0', b'.', b'0'..=b'9'] | [b'1', b'.', b'0']
            )
            || !s.lastmod.is_empty() && !super::valid_date(&s.lastmod)
        {
            return Err("Проверьте параметры карты сайта.");
        }
        if s.menutitle.chars().count() > 128 {
            return Err("Подпись меню до 128 символов.");
        }
        if s.longtitle.chars().count() > 256
            || s.summary.chars().count() > 500
            || s.introtext.chars().count() > 2000
        {
            return Err("Проверьте длину полного заголовка, описания и аннотации.");
        }
        if !matches!(s.og_type.as_str(), "" | "article" | "website" | "profile")
            || !matches!(s.card.as_str(), "" | "summary" | "summary_large_image")
            || s.social_title.chars().count() > 180
            || s.social_description.chars().count() > 500
            || s.image_alt.chars().count() > 420
        {
            return Err("Проверьте параметры соцсетей.");
        }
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
        let social = if s.social_title.is_empty() {
            title.clone()
        } else {
            escape(&s.social_title)
        };
        let desc = if s.social_description.is_empty() {
            &s.description
        } else {
            &s.social_description
        };
        let mut html =
            format!(r#"<title>{title}</title><meta property="og:title" content="{social}">"#);
        if !s.description.is_empty() {
            let description = escape(&s.description);
            html.push_str(&format!(
                r#"<meta name="description" content="{description}">"#
            ))
        }
        if !desc.is_empty() {
            html.push_str(&format!(
                r#"<meta property="og:description" content="{}">"#,
                escape(desc)
            ))
        }
        if !s.og_type.is_empty() {
            html.push_str(&format!(
                r#"<meta property="og:type" content="{}">"#,
                escape(&s.og_type)
            ))
        }
        if !s.image.is_empty() && !s.image_alt.is_empty() {
            html.push_str(&format!(
                r#"<meta property="og:image:alt" content="{}">"#,
                escape(&s.image_alt)
            ))
        }
        if !s.card.is_empty() {
            html.push_str(&format!(r#"<meta name="twitter:card" content="{}"><meta name="twitter:title" content="{social}">"#,escape(&s.card)));
            for (k, v) in [
                ("description", desc),
                ("image", &s.image),
                ("image:alt", &s.image_alt),
            ] {
                if !v.is_empty() && (k != "image:alt" || !s.image.is_empty()) {
                    html.push_str(&format!(
                        r#"<meta name="twitter:{k}" content="{}">"#,
                        escape(v)
                    ))
                }
            }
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
        if !s.schema_type.is_empty() {
            let name = if s.title.is_empty() {
                &self.title
            } else {
                &s.title
            };
            let mut data = serde_json::json!({"@context":"https://schema.org","@type":s.schema_type,"name":name});
            if matches!(
                s.schema_type.as_str(),
                "Article" | "NewsArticle" | "BlogPosting"
            ) {
                data["headline"] = serde_json::json!(name)
            }
            for (key, v) in [
                ("url", &s.canonical),
                ("image", &s.image),
                ("description", &s.description),
            ] {
                if !v.is_empty() {
                    data[key] = serde_json::json!(v)
                }
            }
            // Keep arbitrary text inside the JSON script, including literal closing tags.
            let safe = data
                .to_string()
                .replace('<', "\\u003c")
                .replace('>', "\\u003e")
                .replace('&', "\\u0026");
            html.push_str(&format!(
                r#"<script type="application/ld+json">{safe}</script>"#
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
