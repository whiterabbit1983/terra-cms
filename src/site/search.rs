//! A snapshot owns one lazy index. Access and schedules are always checked on the current view.
use super::{Page, Resource, Site};
use rust_stemmers::{Algorithm, Stemmer};
use std::collections::HashMap;

#[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Index {
    shards: [std::sync::Arc<Shard>; 32],
}
#[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct Shard {
    counts: HashMap<u32, usize>,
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

pub(super) mod grams;
mod shards;
fn document(p: &Page) -> Option<(&str, &str)> {
    (!p.deleted && !p.seo.noindex && matches!(p.resource, Resource::Document))
        .then_some((&p.title, &p.content))
}

// Notify coalesces rapid commits. At most one background snapshot is retained.
static DIRTY: tokio::sync::Notify = tokio::sync::Notify::const_new();
pub(crate) fn schedule() {
    DIRTY.notify_one()
}

pub(super) async fn recover<T: serde::de::DeserializeOwned>(version: u64, slot: i64) -> Option<T> {
    let (hash,raw)=sqlx::query_as::<_,(String,String)>("SELECT checksum,payload FROM search_checkpoint WHERE slot=$1 AND revision=$2 AND length(payload)<=16000000").bind(slot).bind(version as i64).fetch_optional(&crate::db().0).await.ok()??;
    if raw.len() > 16_000_000 || hash != checksum(slot, version, &raw) {
        return None;
    }
    serde_json::from_str(&raw).ok()
}
fn checksum(slot: i64, version: u64, raw: &str) -> String {
    let format = match slot {
        1 => "stem-manifest-v3",
        2 => "grams-manifest-v2",
        _ => "references-v1",
    };
    crate::store::digest(&format!("{format}:{version}:{raw}"))
}
pub(crate) async fn restore(site: &Site) {
    if !site.deferred.is_empty() {
        return;
    }
    if let Some(index) = shards::load(site.version).await {
        let _ = site.search_index.set(Some(index));
    }
    if let Some(masks) = shards::load_masks(site.version).await
        && masks.len() == site.pages.len()
    {
        let _ = site.lookup.grams.set(Some(masks));
    }
}
async fn checkpoint(snapshot: &Site, written: &mut shards::Written) {
    if crate::replica::enabled() {
        return;
    }
    if let Some(Some(index)) = snapshot.search_index.get()
        && written.save(snapshot.version, index).await.is_err()
    {
        eprintln!("Stem checkpoint unavailable")
    }
    if let Some(Some(masks)) = snapshot.lookup.grams.get()
        && masks.len() <= 160000
        && written.save_masks(snapshot.version, masks).await.is_err()
    {
        eprintln!("Mask checkpoint unavailable")
    }
}
pub(super) async fn persist(version: u64, slot: i64, index: &impl serde::Serialize) {
    let Ok(raw) = serde_json::to_string(index) else {
        return;
    };
    if raw.len() > 16_000_000 {
        return;
    }
    let result=sqlx::query("INSERT INTO search_checkpoint(slot,revision,checksum,payload) VALUES($1,$2,$3,$4) ON CONFLICT(slot) DO UPDATE SET revision=excluded.revision,checksum=excluded.checksum,payload=excluded.payload WHERE search_checkpoint.revision<=excluded.revision")
.bind(slot).bind(version as i64).bind(checksum(slot,version,&raw)).bind(raw).execute(&crate::db().0).await;
    if result.is_err() {
        eprintln!("Search checkpoint unavailable")
    }
}
pub(crate) async fn worker() {
    let mut written = shards::Written::default();
    schedule();
    loop {
        DIRTY.notified().await;
        let snapshot = crate::site();
        if !snapshot.deferred.is_empty() {
            continue;
        }
        if snapshot.search_index.get().is_some() && snapshot.lookup.grams.get().is_some() {
            checkpoint(&snapshot, &mut written).await;
            continue;
        }
        let built = snapshot.clone();
        if tokio::task::spawn_blocking(move || {
            // Don't hold the OnceLock during a background build. A racing
            // foreground query may finish first and publish its own result.
            if snapshot.search_index.get().is_none() {
                let _ = snapshot.search_index.set(Index::build(&snapshot));
            }
            if snapshot.lookup.grams.get().is_none() {
                let _ = snapshot.lookup.grams.set(grams::build(&snapshot));
            }
        })
        .await
        .is_err()
        {
            eprintln!("Search warm-up failed")
        } else {
            checkpoint(&built, &mut written).await
        }
    }
}

impl Site {
    pub(crate) fn index_status(&self) -> &'static str {
        match self.search_index.get() {
            None => "cold",
            Some(None) => "limit",
            Some(Some(_)) => "ready",
        }
    }
    pub(super) fn update_single(&mut self, old: &Site, previous: &Page, page: &Page) {
        self.search_index = Default::default();
        if document(previous) == document(page) {
            self.search_index = old.search_index.clone();
            return;
        }
        let Some(Some(index)) = old.search_index.get() else {
            return;
        };
        let mut next = index.clone();
        next.remove(page.id);
        let _ = self.search_index.set(next.add(std::iter::once(page)));
    }
    pub(crate) fn update_index(&mut self, old: &Site) {
        self.search_index = Default::default();
        let Some(Some(index)) = old.search_index.get() else {
            return;
        };
        let mut previous: HashMap<_, _> = old
            .pages
            .iter()
            .filter_map(|p| document(p).map(|d| (p.id, d)))
            .collect();
        let mut changed = std::collections::HashSet::new();
        for p in &self.pages {
            if previous.remove(&p.id) != document(p) {
                changed.insert(p.id);
            }
        }
        changed.extend(previous.into_keys());
        if changed.is_empty() {
            self.search_index = old.search_index.clone();
            return;
        }
        if changed.len() > 256 {
            return;
        }
        let mut next = index.clone();
        for id in &changed {
            next.remove(*id);
        }
        let result = next.add(self.pages.iter().filter(|p| changed.contains(&p.id)));
        let _ = self.search_index.set(result);
    }
}

impl Index {
    fn slot(id: u32) -> usize {
        id as usize % 32
    }
    fn shard(&mut self, id: u32) -> &mut Shard {
        std::sync::Arc::make_mut(&mut self.shards[Self::slot(id)])
    }
    fn remove(&mut self, id: u32) {
        let s = self.shard(id);
        s.counts.remove(&id);
        s.excerpts.remove(&id);
        s.terms.retain(|_, postings| {
            postings.remove(&id);
            !postings.is_empty()
        })
    }
    pub(super) fn build(site: &Site) -> Option<Self> {
        Self::default().add(site.pages.iter())
    }
    fn add<'a>(mut self, pages: impl Iterator<Item = &'a Page>) -> Option<Self> {
        let analyzer = Tokens::new();
        let mut remaining =
            1_000_000usize.checked_sub(self.shards.iter().flat_map(|s| s.counts.values()).sum())?;
        for page in pages {
            if document(page).is_none() {
                continue;
            }
            let shard = self.shard(page.id);
            let start = remaining;
            let body = plain(&page.content);
            for (text, weight) in [(page.title.as_str(), 20), (body.as_str(), 1)] {
                for key in analyzer.split(text) {
                    remaining = remaining.checked_sub(1)?;
                    let score = shard
                        .terms
                        .entry(key)
                        .or_default()
                        .entry(page.id)
                        .or_default();
                    *score = score.saturating_add(weight);
                }
            }
            shard.counts.insert(page.id, start - remaining);
            shard
                .excerpts
                .insert(page.id, body.chars().take(200).collect());
        }
        Some(self)
    }
    pub(super) fn matches(&self, text: &str) -> HashMap<u32, usize> {
        let analyzer = Tokens::new();
        let terms: Vec<_> = analyzer.split(text).take(9).collect();
        self.shards.iter().flat_map(|s| s.matches(&terms)).collect()
    }
    pub(super) fn excerpt(&self, id: u32) -> String {
        self.shards[Self::slot(id)]
            .excerpts
            .get(&id)
            .cloned()
            .unwrap_or_default()
    }
}
impl Shard {
    fn matches(&self, terms: &[String]) -> HashMap<u32, usize> {
        let mut lists = vec![];
        for term in terms {
            let Some(list) = self.terms.get(term) else {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incremental_equals_rebuild() {
        let old: Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
        old.search_index.get_or_init(|| Index::build(&old));
        let mut next = old.clone();
        next.pages[1].content = "New forest walks".into();
        next.pages[2].seo.noindex = true;
        next.pages.pop();
        next.update_index(&old);
        let before = old.search_index.get().unwrap().as_ref().unwrap();
        let after = next.search_index.get().unwrap().as_ref().unwrap();
        assert!(std::sync::Arc::ptr_eq(&before.shards[1], &after.shards[1]));
        assert!(!std::sync::Arc::ptr_eq(&before.shards[2], &after.shards[2]));
        assert!(next.search_index.get().unwrap() == &Index::build(&next));
        assert!(old.search_index.get().unwrap() == &Index::build(&old));
        let mut same = next.clone();
        same.pages[0].published = false;
        same.update_index(&next);
        assert!(std::sync::Arc::ptr_eq(
            &next.search_index,
            &same.search_index
        ));
    }

    #[test]
    fn russian_and_english_inflections() {
        let mut site: Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
        site.pages[0].content = "Лесными тропами. Walkers walking.".into();
        let index = Index::build(&site).unwrap();
        assert!(index.matches("лесная тропа walk").contains_key(&1));
        assert!(index.matches("тропа absent").is_empty());
    }
}
