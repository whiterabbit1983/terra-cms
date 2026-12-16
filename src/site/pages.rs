//! Ordered copy-on-write page segments. Mutable iteration detaches visited
//! segments, so point edits should use positions rather than scanning mutably.
use super::Page;
use std::{
    ops::{Index, IndexMut},
    sync::Arc,
};
const WIDTH: usize = 256;
#[derive(Clone, Default)]
// Exclusive end offsets allow short segments after structural changes.
pub struct Pages(Vec<Arc<Vec<Page>>>, Vec<usize>);
impl Pages {
    pub fn len(&self) -> usize {
        self.1.last().copied().unwrap_or(0)
    }
    fn locate(&self, i: usize) -> (usize, usize) {
        // Packed prefix: structural edits near the end should not slow down
        // earlier random access. Every segment is at most WIDTH entries.
        let packed = i / WIDTH;
        if (packed == 0 || self.1.get(packed - 1) == Some(&(packed * WIDTH)))
            && self.1.get(packed).is_some_and(|end| i < *end)
        {
            return (packed, i % WIDTH);
        }
        let n = self.1.partition_point(|end| *end <= i);
        (n, i - if n == 0 { 0 } else { self.1[n - 1] })
    }
    fn offsets(&mut self, start: usize) {
        self.1.truncate(start);
        for segment in &self.0[start..] {
            self.1.push(self.len() + segment.len());
        }
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn get(&self, i: usize) -> Option<&Page> {
        let (n, j) = self.locate(i);
        self.0.get(n)?.get(j)
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Page> {
        self.into_iter()
    }
    pub fn iter_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Page> {
        self.into_iter()
    }
    pub fn push(&mut self, page: Page) {
        if self.0.last().is_none_or(|v| v.len() == WIDTH) {
            self.1.push(self.len());
            self.0.push(Arc::new(Vec::new()))
        }
        Arc::make_mut(self.0.last_mut().unwrap()).push(page);
        *self.1.last_mut().unwrap() += 1;
    }
    pub fn insert(&mut self, i: usize, p: Page) {
        if i == self.len() {
            return self.push(p);
        }
        let (n, j) = self.locate(i);
        let segment = Arc::make_mut(&mut self.0[n]);
        segment.insert(j, p);
        if segment.len() > WIDTH {
            let tail = segment.split_off(WIDTH / 2);
            self.0.insert(n + 1, Arc::new(tail));
        }
        self.offsets(n);
    }
    pub fn remove(&mut self, i: usize) -> Page {
        let (n, j) = self.locate(i);
        let segment = Arc::make_mut(&mut self.0[n]);
        let p = segment.remove(j);
        if segment.is_empty() {
            self.0.remove(n);
        }
        self.offsets(n);
        p
    }
    pub fn retain(&mut self, mut f: impl FnMut(&Page) -> bool) {
        self.0.retain_mut(|segment| {
            let mut keep = [false; WIDTH];
            for (slot, p) in keep.iter_mut().zip(segment.iter()) {
                *slot = f(p)
            }
            if keep[..segment.len()].contains(&false) {
                let mut flags = keep.into_iter();
                Arc::make_mut(segment).retain(|_| flags.next().unwrap());
            }
            !segment.is_empty()
        });
        self.offsets(0);
    }
    #[cfg(test)]
    pub fn swap(&mut self, i: usize, j: usize) {
        let p = self[i].clone();
        self[i] = self[j].clone();
        self[j] = p
    }
    #[cfg(test)]
    pub fn pop(&mut self) -> Option<Page> {
        let n = self.len();
        if n == 0 {
            None
        } else {
            Some(self.remove(n - 1))
        }
    }
    #[cfg(test)]
    pub fn last(&self) -> Option<&Page> {
        self.iter().next_back()
    }
    #[cfg(test)]
    pub fn last_mut(&mut self) -> Option<&mut Page> {
        self.iter_mut().next_back()
    }
}
impl From<Vec<Page>> for Pages {
    fn from(v: Vec<Page>) -> Self {
        let mut pages = Self::default();
        for p in v {
            pages.push(p)
        }
        pages
    }
}
impl Index<usize> for Pages {
    type Output = Page;
    fn index(&self, i: usize) -> &Page {
        self.get(i).unwrap()
    }
}
impl IndexMut<usize> for Pages {
    fn index_mut(&mut self, i: usize) -> &mut Page {
        let (n, j) = self.locate(i);
        &mut Arc::make_mut(&mut self.0[n])[j]
    }
}
type Segments<'a> = std::slice::Iter<'a, Arc<Vec<Page>>>;
type Mutable<'a> = std::slice::IterMut<'a, Arc<Vec<Page>>>;
impl<'a> IntoIterator for &'a Pages {
    type Item = &'a Page;
    type IntoIter =
        std::iter::FlatMap<Segments<'a>, &'a Vec<Page>, fn(&'a Arc<Vec<Page>>) -> &'a Vec<Page>>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter().flat_map(Arc::as_ref)
    }
}
impl<'a> IntoIterator for &'a mut Pages {
    type Item = &'a mut Page;
    type IntoIter = std::iter::FlatMap<
        Mutable<'a>,
        &'a mut Vec<Page>,
        fn(&'a mut Arc<Vec<Page>>) -> &'a mut Vec<Page>,
    >;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut().flat_map(Arc::make_mut)
    }
}
impl serde::Serialize for Pages {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self)
    }
}
impl<'de> serde::Deserialize<'de> for Pages {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Vec::<Page>::deserialize(d).map(Into::into)
    }
}
#[test]
fn structural_sharing() {
    let site: super::Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
    let mut flat = vec![site.pages[0].clone(); 1025];
    for (i, p) in flat.iter_mut().enumerate() {
        p.id = i as u32;
    }
    let old = Pages::from(flat.clone());
    let mut next = old.clone();
    flat.insert(17, flat[0].clone());
    next.insert(17, next[0].clone());
    assert!(next.remove(256) == flat.remove(256));
    next.retain(|p| p.id < 256 || p.id >= 512);
    flat.retain(|p| p.id < 256 || p.id >= 512);
    assert_eq!(next.len(), flat.len());
    for (i, p) in flat.iter().enumerate() {
        assert!(&next[i] == p)
    }
    assert!(Arc::ptr_eq(next.0.last().unwrap(), old.0.last().unwrap()));
}
#[test]
fn detach_one_segment() {
    let site: super::Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
    let old = Pages::from(vec![site.pages[0].clone(); 513]);
    let mut next = old.clone();
    next[256].title = "Updated".into();
    assert_eq!(next.len(), 513);
    for i in 0..3 {
        assert_eq!(Arc::ptr_eq(&old.0[i], &next.0[i]), i != 1)
    }
    let decoded: Pages = serde_json::from_str(&serde_json::to_string(&next).unwrap()).unwrap();
    assert!(decoded.iter().eq(next.iter()));
}
