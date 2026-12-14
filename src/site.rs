use crate::render;
use pulldown_cmark::{Parser, html};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashSet};

type Fields = BTreeMap<String, String>;

#[derive(Deserialize, Serialize, PartialEq)]
struct Variable {
    template: String,
    kind: String,
    fallback: String,
    options: Vec<String>,
}

impl Variable {
    fn accepts(&self, value: &str) -> bool {
        value.is_empty()
            || match self.kind.as_str() {
                "number" => value.parse::<f64>().is_ok_and(f64::is_finite),
                "select" => self.options.iter().any(|x| x == value),
                "image" => value
                    .strip_prefix("/media/")
                    .is_some_and(|id| id.parse::<u64>().is_ok()),
                "text" | "textarea" => true,
                _ => false,
            }
    }
}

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
    #[serde(default)]
    variables: BTreeMap<String, Variable>,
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
            && self.variables == other.variables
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
        for (name, tv) in &self.variables {
            if !name_ok(name)
                || matches!(
                    name.as_str(),
                    "url" | "content" | "title" | "pagetitle" | "id" | "lang"
                )
                || (!tv.template.is_empty() && !self.templates.contains_key(&tv.template))
                || !matches!(
                    tv.kind.as_str(),
                    "text" | "number" | "textarea" | "select" | "image"
                )
                || (tv.kind == "select" && tv.options.is_empty())
                || !tv.accepts(&tv.fallback)
            {
                return Err("Проверьте имя, шаблон и значение по умолчанию у TV.");
            }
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
            for (name, value) in &p.fields {
                if let Some(tv) = self.variables.get(name)
                    && (tv.template.is_empty() || tv.template == p.template)
                    && !tv.accepts(value)
                {
                    return Err("Значение поля не соответствует типу TV.");
                }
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
        for (name, tv) in &self.variables {
            if tv.template.is_empty() || tv.template == p.template {
                fields
                    .entry(name.clone())
                    .or_insert_with(|| tv.fallback.clone());
            } else {
                fields.remove(name);
            }
        }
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
        let mut languages = Vec::new();
        if let Some(group) = p.fields.get("translation").filter(|s| !s.is_empty()) {
            for x in self
                .pages
                .iter()
                .filter(|x| x.fields.get("translation") == Some(group))
            {
                if let Some(url) = self.path(x, false) {
                    let lang = &self.context(x).lang;
                    languages.push(json!({"url":url,"title":if lang.is_empty(){"ru"}else{lang}}));
                }
            }
        }
        let body = markdown(&p.content);
        let links: BTreeMap<_, _> = self
            .pages
            .iter()
            .filter_map(|x| self.path(x, false).map(|path| (x.id.to_string(), path)))
            .collect();
        render::run(
            &json!({"template":self.templates[&p.template],"chunks":self.chunks,"menu":menu,"languages":languages,"html":body,"fields":fields,"links":links,"settings":self.settings,"snippets":self.snippets,"plugins":self.plugins}),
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
    fn variables_and_translations() {
        let mut site = demo();
        site.templates
            .insert("Base".into(), "[[*price]] [[Languages]]".into());
        site.variables.insert(
            "price".into(),
            Variable {
                template: "Base".into(),
                kind: "number".into(),
                fallback: "10".into(),
                options: vec![],
            },
        );
        for p in &mut site.pages[..2] {
            p.fields.insert("translation".into(), "home".into());
        }
        site.pages[1].lang = "en".into();
        let html = site.render(&site.pages[0]).unwrap();
        assert!(html.starts_with("10 ") && html.contains("href=\"/about\">en"));
        site.pages[0].fields.insert("price".into(), "bad".into());
        assert!(site.validate().is_err());
    }

    #[test]
    fn invalid_tree() {
        let mut site = demo();
        site.pages[1].parent = site.pages[1].id;
        assert!(site.validate().is_err());
    }
}
