//! A cache belongs to one database, never to the browser or a site revision.
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};
const LIMIT: usize = 16 * 1024 * 1024;
#[derive(Default)]
pub(super) struct Cache {
    entries: HashMap<String, Arc<str>>,
    fifo: VecDeque<String>,
    bytes: usize,
}
impl Cache {
    pub(super) fn get(&self, key: &str) -> Option<Arc<str>> {
        self.entries.get(key).cloned()
    }
    pub(super) fn insert(&mut self, key: &str, value: Arc<str>) {
        if value.len() > LIMIT || self.entries.contains_key(key) {
            return;
        }
        while self.bytes + value.len() > LIMIT || self.entries.len() >= 1024 {
            let first = self.fifo.pop_front().unwrap();
            self.bytes -= self.entries.remove(&first).unwrap().len();
        }
        self.bytes += value.len();
        self.entries.insert(key.to_owned(), value);
        self.fifo.push_back(key.to_owned());
    }
}
#[test]
fn bounded() {
    let mut c = Cache::default();
    for i in 0..1030 {
        c.insert(&i.to_string(), "small".into())
    }
    assert!(c.get("0").is_none());
    assert_eq!(c.entries.len(), 1024);
    let large: Arc<str> = "x".repeat(LIMIT / 2 + 1).into();
    c.insert("a", large.clone());
    c.insert("b", large);
    assert!(c.get("a").is_none());
    assert_eq!(c.bytes, LIMIT / 2 + 1)
}
