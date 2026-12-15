//! A snapshot owns one lazy index. Access and schedules are always checked on the current view.
use super::{Resource, Site};
use rust_stemmers::{Algorithm, Stemmer};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Index {
    terms: HashMap<String, HashMap<u32, u16>>,
    excerpts: HashMap<u32, String>,
}

struct Tokens {
    ru: Stemmer,
    en: Stemmer,
}
impl Tokens {
    fn new() -> Self {
        Self {
            ru: Stemmer::create(Algorithm::Russian),
            en: Stemmer::create(Algorithm::English),
        }
    }
    fn split<'a>(&'a self, text: &'a str) -> impl Iterator<Item = String> + 'a {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty() && s.len() <= 128)
            .map(|s| {
                let lower = s.to_lowercase().replace('ё', "е");
                let stemmer = if lower.is_ascii() { &self.en } else { &self.ru };
                stemmer.stem(&lower).into_owned()
            })
    }
}

pub(super) fn plain(content: &str) -> String {
    let mut plain = String::new();
    for event in pulldown_cmark::Parser::new(content) {
        if let pulldown_cmark::Event::Text(s) | pulldown_cmark::Event::Code(s) = event {
            plain.push_str(&s);
            plain.push(' ');
        }
    }
    plain
}

impl Index {
    pub(super) fn build(site: &Site) -> Option<Self> {
        let mut index = Self::default();
        let analyzer = Tokens::new();
        let mut remaining = 1_000_000usize;
        for page in &site.pages {
            if page.deleted || page.seo.noindex || !matches!(page.resource, Resource::Document) {
                continue;
            }
            let body = plain(&page.content);
            for (text, weight) in [(page.title.as_str(), 20), (body.as_str(), 1)] {
                for key in analyzer.split(text) {
                    remaining = remaining.checked_sub(1)?;
                    let score = index
                        .terms
                        .entry(key)
                        .or_default()
                        .entry(page.id)
                        .or_default();
                    *score = score.saturating_add(weight);
                }
            }
            index
                .excerpts
                .insert(page.id, body.chars().take(200).collect());
        }
        Some(index)
    }
    pub(super) fn matches(&self, text: &str) -> HashMap<u32, usize> {
        let analyzer = Tokens::new();
        let mut lists = vec![];
        for term in analyzer.split(text).take(9) {
            let Some(list) = self.terms.get(&term) else {
                return HashMap::new();
            };
            lists.push(list)
        }
        if lists.len() > 8 || lists.is_empty() {
            return HashMap::new();
        }
        lists.sort_by_key(|list| list.len());
        lists[0]
            .keys()
            .filter_map(|id| {
                let score: Option<usize> = lists
                    .iter()
                    .map(|list| list.get(id).copied().map(usize::from))
                    .sum();
                Some((*id, score?))
            })
            .collect()
    }
    pub(super) fn excerpt(&self, id: u32) -> String {
        self.excerpts.get(&id).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn russian_and_english_inflections() {
        let mut site: Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
        site.pages[0].content = "Лесными тропами. Walkers walking.".into();
        let index = Index::build(&site).unwrap();
        assert!(index.matches("лесная тропа walk").contains_key(&1));
        assert!(index.matches("тропа absent").is_empty());
    }
}
