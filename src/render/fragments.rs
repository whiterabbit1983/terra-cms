use super::Renderer;
use std::{
    collections::HashMap,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Hash, Eq, PartialEq)]
struct Key {
    revision: u64,
    generation: u64,
    page: u32,
    depth: usize,
    chunk: String,
}
struct Entry {
    body: String,
    tags: usize,
    calls: usize,
}
#[derive(Default)]
struct Cache {
    entries: HashMap<Key, Arc<Entry>>,
    size: usize,
    epoch: u64,
}
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Default::default);
static HITS: AtomicU64 = AtomicU64::new(0);
pub fn hits() -> u64 {
    HITS.load(Ordering::Relaxed)
}
pub fn clear() {
    let mut cache = CACHE.lock().unwrap();
    *cache = Cache {
        epoch: cache.epoch.wrapping_add(1),
        ..Default::default()
    };
}

impl Renderer<'_> {
    pub(super) fn fragment(
        &mut self,
        chunk: &str,
        depth: usize,
        bypass: bool,
    ) -> Result<(), &'static str> {
        let source = self.data["chunks"][chunk]
            .as_str()
            .ok_or("Нет чанка для кеша.")?;
        let Some(listing) = self.listing.filter(|l| !bypass && l.fragments_allowed()) else {
            return self.render(source, depth + 1, &Default::default());
        };
        let key = Key {
            revision: listing.site.version,
            generation: crate::packages::generation(),
            page: listing.current.id,
            depth,
            chunk: chunk.to_owned(),
        };
        let (epoch, cached) = {
            let cache = CACHE.lock().unwrap();
            (cache.epoch, cache.entries.get(&key).cloned())
        };
        if let Some(entry) = cached {
            self.budget = self.budget.checked_sub(entry.tags).ok_or("tag limit")?;
            self.calls = self.calls.checked_sub(entry.calls).ok_or("call limit")?;
            HITS.fetch_add(1, Ordering::Relaxed);
            return self.push(&entry.body);
        }
        let (start, tags, calls, outer) = (self.out.len(), self.budget, self.calls, self.cacheable);
        self.cacheable = true;
        self.render(source, depth + 1, &Default::default())?;
        let safe = self.cacheable;
        self.cacheable &= outer;
        let size = self.out.len() - start + chunk.len() + 192;
        if safe && size <= 256_000 {
            let mut cache = CACHE.lock().unwrap();
            if cache.epoch == epoch && !cache.entries.contains_key(&key) {
                if cache.size + size > 8_000_000 {
                    cache.entries.clear();
                    cache.size = 0
                }
                cache.entries.insert(
                    key,
                    Arc::new(Entry {
                        body: self.out[start..].to_string(),
                        tags: tags - self.budget,
                        calls: calls - self.calls,
                    }),
                );
                cache.size += size;
            }
        }
        Ok(())
    }
}
