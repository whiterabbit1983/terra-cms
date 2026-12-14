use crate::render;
use pulldown_cmark::{Parser, html};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashSet};

type Fields = BTreeMap<String, String>;

#[derive(Deserialize, Serialize)]
pub struct Site {
    pub version: u64,
    pub pages: Vec<Page>,
    templates: Fields,
    chunks: Fields,
    #[serde(default)]
    snippets: Fields,
    #[serde(default)]
    plugins: Fields,
    #[serde(default)]
    settings: Fields,
}

#[derive(Deserialize, Serialize)]
pub struct Page {
    pub id: u32,
    parent: u32,
    slug: String,
    title: String,
    content: String,
    template: String,
    fields: Fields,
    published: bool,
    menu: bool,
    #[serde(default)]
    deleted: bool,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    start: u64,
    #[serde(default)]
    end: u64,
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn markdown(content: &str) -> String {
    let mut body = String::new();
    html::push_html(&mut body, Parser::new(content));
    ammonia::clean(&body)
}

impl Site {
    pub fn same_elements(&self, other: &Self) -> bool {
        self.templates == other.templates
            && self.chunks == other.chunks
            && self.snippets == other.snippets
            && self.plugins == other.plugins
            && self.settings == other.settings
    }

    pub fn expires(&self) -> u64 {
        let t = now();
        self.pages
            .iter()
            .flat_map(|p| [p.start, p.end])
            .filter(|v| *v > t)
            .min()
            .unwrap_or(u64::MAX)
    }

    fn context<'a>(&'a self, mut p: &'a Page) -> &'a Page {
        while p.id != 1 && p.lang.is_empty() {
            p = self
                .pages
                .iter()
                .find(|x| x.id == p.parent)
                .expect("validated parent");
        }
        p
    }

    fn path<'a>(&'a self, mut p: &'a Page, preview: bool) -> Option<String> {
        let mut parts = vec![];
        loop {
            if !preview
                && (!p.published || p.deleted || p.start > now() || (p.end != 0 && p.end <= now()))
            {
                return None;
            }
            if p.id == 1 {
                break;
            }
            if parts.len() >= 32 {
                return None;
            }
            parts.push(p.slug.as_str());
            p = self.pages.iter().find(|x| x.id == p.parent)?;
        }
        parts.reverse();
        Some(format!("/{}", parts.join("/")))
    }

    pub fn find(&self, path: &str) -> Option<&Page> {
        self.pages
            .iter()
            .find(|p| self.path(p, false).as_deref() == Some(path))
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if self.pages.len() > 500
            || !self
                .pages
                .iter()
                .any(|p| p.id == 1 && p.parent == 0 && p.slug.is_empty())
        {
            return Err("Нужна главная страница. Лимит: 500 страниц.");
        }
        let name_ok = |s: &String| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        };
        if !self
            .templates
            .keys()
            .chain(self.chunks.keys())
            .chain(self.snippets.keys())
            .chain(self.plugins.keys())
            .chain(self.settings.keys())
            .all(name_ok)
        {
            return Err("Имена элементов: латиница, цифры, дефис или подчёркивание.");
        }
        if self.plugins.len() > 12 || self.snippets.len() > 64 {
            return Err("Лимит: 12 плагинов и 64 сниппета");
        }
        for code in self.plugins.values().chain(self.snippets.values()) {
            render::check(code)?;
        }
        let mut ids = HashSet::new();
        let mut paths = HashSet::new();
        for p in &self.pages {
            if p.id == 0
                || !ids.insert(p.id)
                || p.title.trim().is_empty()
                || !self.templates.contains_key(&p.template)
            {
                return Err("Проверьте ID, заголовок и шаблон страниц.");
            }
            if (p.id == 1 && p.deleted)
                || (!p.lang.is_empty() && (!name_ok(&p.lang) || p.lang.len() > 16))
                || (p.end != 0 && p.start >= p.end)
            {
                return Err("Проверьте язык, период публикации и главную страницу.");
            }
            if p.id != 1
                && (!name_ok(&p.slug)
                    || (p.parent == 1 && matches!(p.slug.as_str(), "admin" | "media")))
            {
                return Err(
                    "Некорректный адрес. Используйте латиницу, цифры, дефис и подчёркивание. /admin и /media зарезервированы.",
                );
            }
            if !p.fields.keys().all(name_ok)
                || p.fields
                    .keys()
                    .any(|k| matches!(k.as_str(), "title" | "pagetitle" | "content" | "url"))
            {
                return Err("Проверьте имена дополнительных полей.");
            }
            if !paths.insert(
                self.path(p, true)
                    .ok_or("Недопустимый родитель, цикл или глубина более 32.")?,
            ) {
                return Err("Этот адрес уже занят.");
            }
        }
        Ok(())
    }

    pub fn render(&self, p: &Page) -> Result<String, &'static str> {
        let mut fields = p.fields.clone();
        fields
            .entry("heading".into())
            .or_insert_with(|| p.title.clone());
        fields.insert("pagetitle".into(), p.title.clone());
        fields.insert("title".into(), p.title.clone());
        fields.insert("url".into(), self.path(p, true).ok_or("Нет адреса")?);
        let context = self.context(p);
        let lang = if context.lang.is_empty() {
            "ru"
        } else {
            &context.lang
        };
        fields.insert("lang".into(), lang.to_string());
        fields.insert("id".into(), p.id.to_string());
        let menu: Vec<_> = self
            .pages
            .iter()
            .filter(|x| x.menu && self.context(x).id == context.id)
            .filter_map(|x| {
                self.path(x, false)
                    .map(|url| json!({"title":x.title,"url":url}))
            })
            .collect();
        let body = markdown(&p.content);
        let links: BTreeMap<_, _> = self
            .pages
            .iter()
            .filter_map(|x| self.path(x, false).map(|path| (x.id.to_string(), path)))
            .collect();
        render::run(
            &json!({"template":self.templates[&p.template],"chunks":self.chunks,"menu":menu,"html":body,"fields":fields,"links":links,"settings":self.settings,"snippets":self.snippets,"plugins":self.plugins}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Site {
        serde_json::from_str(include_str!("../demo.json")).unwrap()
    }
    #[test]
    fn published_tree() {
        let mut site = demo();
        site.validate().unwrap();
        assert!(site.find("/about").is_some());
        site.pages[0].published = false;
        assert!(site.find("/about").is_none());
    }
    #[test]
    fn trash_schedule_context() {
        let mut site = demo();
        site.pages[2].deleted = true;
        assert!(site.find("/routes/pines").is_none());
        site.pages[2].deleted = false;
        site.pages[2].start = now() + 3600;
        assert!(site.find("/routes/pines").is_none());
        site.pages[2].start = 0;
        site.pages[2].lang = "de".into();
        assert_eq!(site.context(&site.pages[3]).lang, "de");
        assert!(!markdown("<script>bad()</script>").contains("<script>"));
    }

    #[test]
    fn invalid_tree() {
        let mut site = demo();
        site.pages[1].parent = site.pages[1].id;
        assert!(site.validate().is_err());
    }
}
