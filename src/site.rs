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
}

impl Site {
    fn path<'a>(&'a self, mut p: &'a Page, preview: bool) -> Option<String> {
        let mut parts = vec![];
        loop {
            if !preview && !p.published {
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
        if !self.templates.keys().chain(self.chunks.keys()).all(name_ok) {
            return Err("Имена элементов: латиница, цифры, дефис или подчёркивание.");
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
            if p.id != 1 && (!name_ok(&p.slug) || (p.parent == 1 && p.slug == "admin")) {
                return Err(
                    "Некорректный адрес. Используйте латиницу, цифры, дефис и подчёркивание. /admin зарезервирован.",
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
        let menu: Vec<_> = self
            .pages
            .iter()
            .filter(|x| x.menu)
            .filter_map(|x| {
                self.path(x, false)
                    .map(|url| json!({"title":x.title,"url":url}))
            })
            .collect();
        let mut body = String::new();
        html::push_html(&mut body, Parser::new(&p.content));
        render::run(
            &json!({"template":self.templates[&p.template],"chunks":self.chunks,"menu":menu,"html":body,"fields":fields}),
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
    fn invalid_tree() {
        let mut site = demo();
        site.pages[1].parent = site.pages[1].id;
        assert!(site.validate().is_err());
    }
}
