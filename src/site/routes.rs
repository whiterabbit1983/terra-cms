use super::{Page, Resource, Site};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, PartialEq, Clone)]
pub(super) struct Redirect {
    target: u32,
    status: u16,
}

impl Site {
    pub(super) fn validate_routes(&self) -> Result<(), &'static str> {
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
