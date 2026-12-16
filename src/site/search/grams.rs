//! Conservative negative filter for unstemmed substring queries. Bit collisions
//! cost an extra exact check; neither scores nor access decisions use the filter.
use super::{document, plain};
use crate::site::Site;
#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub(in crate::site) struct Mask([u64; 4]);
impl Mask {
    fn add(&mut self, text: &str) {
        for t in text.as_bytes().windows(3) {
            let h = usize::from(t[0]) * 31 * 31 + usize::from(t[1]) * 31 + usize::from(t[2]);
            self.0[(h >> 6) & 3] |= 1 << (h & 63)
        }
    }
    pub(in crate::site) fn terms(terms: &[&str]) -> Self {
        let mut mask = Self::default();
        for term in terms {
            mask.add(term)
        }
        mask
    }
    pub(in crate::site) fn permits(self, query: Self) -> bool {
        self.0
            .iter()
            .zip(query.0)
            .all(|(&stored, q)| stored & q == q)
    }
}
pub(in crate::site) fn build(site: &Site) -> Option<Vec<Mask>> {
    if site.pages.len() > 1_000_000 {
        return None;
    }
    let mut remaining = 64_000_000usize;
    let mut result = Vec::with_capacity(site.pages.len());
    for p in &site.pages {
        let mut mask = Mask::default();
        if let Some((title, source)) = document(p) {
            remaining = remaining.checked_sub(title.len() + source.len())?;
            mask.add(&title.to_lowercase());
            mask.add(&plain(source).to_lowercase());
        }
        result.push(mask)
    }
    Some(result)
}
#[test]
fn no_false_negatives() {
    let mut m = Mask::default();
    let text = plain("Мост **над** рекой. Straße").to_lowercase();
    m.add(&text);
    for (i, _) in text.char_indices() {
        for (j, _) in text.char_indices().filter(|(j, _)| *j >= i) {
            assert!(m.permits(Mask::terms(&[&text[i..j]])))
        }
    }
    assert!(!m.permits(Mask::terms(&["unrelated"])))
}
