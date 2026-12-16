use super::{Page, Resource, Site};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, PartialEq, Clone)]
pub(super) struct Redirect {
    target: u32,
    status: u16,
}

#[derive(Serialize, Deserialize, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Format {
    #[default]
    Default,
    Html,
    Txt,
    Xml,
    Json,
}
#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct SlugRules {
    pub enabled: bool,
    pub separator: String,
    pub length: u8,
    pub append_id: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remember: bool,
}
impl Format {
    pub(super) fn suffix(self) -> &'static str {
        match self {
            Self::Default => "",
            Self::Html => ".html",
            Self::Txt => ".txt",
            Self::Xml => ".xml",
            Self::Json => ".json",
        }
    }
    pub(crate) fn mime(self) -> &'static str {
        match self {
            Self::Default | Self::Html => "text/html; charset=utf-8",
            Self::Txt => "text/plain; charset=utf-8",
            Self::Xml => "application/xml; charset=utf-8",
            Self::Json => "application/json",
        }
    }
}

#[derive(Serialize, Deserialize, PartialEq, Clone)]
pub(super) struct Context {
    name: String,
    #[serde(default)]
    pub(super) disabled: bool,
    #[serde(default)]
    isolated: bool,
}

impl Page {
    pub(super) fn valid_response(&self) -> bool {
        if self.mime.is_empty() && self.suffix.is_empty() {
            return true;
        }
        if self.suffix.len() > 17
            || !self.suffix.strip_prefix('.').is_some_and(|s| {
                !s.is_empty()
                    && s.bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            })
        {
            return false;
        }
        let vendor = |ending: &str| {
            self.mime.len() <= 96
                && self
                    .mime
                    .strip_prefix("application/vnd.")
                    .and_then(|v| v.strip_suffix(ending))
                    .is_some_and(|v| {
                        !v.is_empty()
                            && v.bytes().all(|c| {
                                c.is_ascii_lowercase() || c.is_ascii_digit() || b".-".contains(&c)
                            })
                    })
        };
        match self.format {
            Format::Txt => matches!(
                self.mime.as_str(),
                "text/plain"
                    | "text/csv"
                    | "text/calendar"
                    | "text/markdown"
                    | "text/tab-separated-values"
            ),
            Format::Json => self.mime == "application/json" || vendor("+json"),
            Format::Xml => {
                matches!(
                    self.mime.as_str(),
                    "application/xml" | "application/rss+xml" | "application/atom+xml"
                ) || vendor("+xml")
            }
            _ => false,
        }
    }
}

impl Site {
    pub(super) fn isolated(&self, page: &Page) -> bool {
        !self.contexts.is_empty()
            && self
                .contexts
                .get(&page.id.to_string())
                .is_some_and(|c| c.isolated)
    }
    pub(super) fn validate_routes(&self) -> Result<(), &'static str> {
        if self.slug_rules.as_ref().is_some_and(|r| {
            !matches!(r.separator.as_str(), "-" | "_") || !(12..=96).contains(&r.length)
        }) {
            return Err("Проверьте правила адреса: 12–96 символов и разделитель - или _.");
        }
        let mut names = std::collections::HashSet::new();
        for (root, c) in &self.contexts {
            if c.name.trim().is_empty()
                || c.name.trim() != c.name
                || c.name.chars().count() > 80
                || !names.insert(c.name.to_lowercase())
                || !self.pages.iter().any(|p| {
                    p.id.to_string() == *root
                        && (p.id == 1 || !p.domain.is_empty())
                        && !matches!(p.resource, Resource::Weblink(_))
                })
            {
                return Err(
                    "Проверьте название и корень контекста. Названия должны быть уникальны.",
                );
            }
        }
        for p in &self.pages {
            if !p.valid_response() {
                return Err("Проверьте расширение и MIME-тип документа.");
            }
            if p.format != Format::Default
                && (p.id == 1
                    || !p.domain.is_empty()
                    || matches!(p.resource, Resource::Weblink(_))
                    || self.error_pages.values().any(|id| *id == p.id))
            {
                return Err("Для корня, ссылок и страниц ошибок нужен стандартный формат.");
            }
        }
        let target = |id| {
            self.pages
                .iter()
                .any(|p| p.id == id && !matches!(p.resource, Resource::Weblink(_)))
        };
        for (path, rule) in &self.redirects {
            if !path.is_ascii()
                || !path.starts_with('/')
                || !crate::files::valid(&path[1..])
                || matches!(
                    path.split('/').nth(1),
                    Some("admin" | "files" | "media" | "account")
                )
                || !matches!(rule.status, 301 | 302 | 307 | 308)
                || !target(rule.target)
            {
                return Err("Проверьте старый путь, код перенаправления и целевую страницу.");
            }
        }
        if self
            .error_pages
            .iter()
            .any(|(code, id)| !matches!(code.as_str(), "403" | "404" | "500") || !target(*id))
        {
            return Err("Проверьте привязки страниц ошибок.");
        }
        Ok(())
    }

    // Only called on validated snapshots, after checking the actor's own changes.
    pub(crate) fn remember_paths(&mut self, old: &Site) -> Result<(), &'static str> {
        if !self.slug_rules.as_ref().is_some_and(|r| r.remember)
            || !self.pages.iter().any(|p| {
                old.by_id(p.id).is_some_and(|q| {
                    q.slug != p.slug
                        || q.parent != p.parent
                        || q.suffix != p.suffix
                        || q.format != p.format
                })
            })
        {
            return Ok(());
        }
        let before = old.public_view(None);
        let after = self.public_view(None);
        let used = after
            .pages
            .iter()
            .filter_map(|p| after.path(p, true))
            .collect::<std::collections::HashSet<_>>();
        let mut add = vec![];
        for p in &before.pages {
            if p.id == 1 || matches!(p.resource, Resource::Weblink(_)) {
                continue;
            }
            let Some(path) = before.visible_url(p) else {
                continue;
            };
            if path.starts_with("//")
                || !crate::files::valid(&path[1..])
                || used.contains(&path)
                || self.redirects.contains_key(&path)
                || old.redirects.contains_key(&path)
            {
                continue;
            }
            if let Some(q) = after.by_id(p.id)
                && !matches!(q.resource, Resource::Weblink(_))
                && after.visible_url(q).is_some_and(|v| !v.starts_with("//"))
            {
                add.push((
                    path,
                    Redirect {
                        target: p.id,
                        status: 301,
                    },
                ));
                if add.len() > 256 {
                    return Err("За раз можно автоматически перенаправить до 256 адресов.");
                }
            }
        }
        if !add.is_empty() {
            self.redirects.extend(add);
            self.validate_routes()?
        }
        Ok(())
    }
    fn destination(&self, id: u32, host: &str) -> Option<(&Page, String)> {
        let p = self.pages.iter().find(|p| p.id == id)?;
        let full = self.visible_url(p)?;
        let path = if let Some(domain) = full.strip_prefix("//") {
            let (name, rest) = domain.split_once('/')?;
            if name != host {
                return None;
            }
            format!("/{rest}")
        } else {
            full
        };
        (self.find_host(&path, host)?.id == id).then_some((p, path))
    }

    pub fn redirect(&self, path: &str, host: &str) -> Option<(u16, String)> {
        let rule = self.redirects.get(path)?;
        let (_, url) = self.destination(rule.target, host)?;
        (path != url).then_some((rule.status, url))
    }

    pub fn error_page(&self, status: u16, host: &str) -> Option<&Page> {
        let id = self.error_pages.get(&status.to_string())?;
        self.destination(*id, host).map(|(p, _)| p)
    }
}
