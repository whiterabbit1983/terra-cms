//! Derived indices never enter the database, snapshots or manager responses.
use super::{Page, Site};
use serde_json::Value;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Default)]
pub(super) struct Lookup {
    pub(super) branches:
        std::sync::Mutex<HashMap<String, std::sync::Arc<super::management::BranchIndex>>>,
    pub(super) tv_index: std::sync::Mutex<super::table::TvIndex>,
    pub(super) labels: OnceLock<Option<Vec<String>>>,
    positions: OnceLock<HashMap<u32, usize>>,
    pub routes: Option<std::sync::Arc<HashMap<String, u32>>>,
    pub(super) stable: bool,
    links: std::sync::Arc<OnceLock<Value>>,
}

// A cloned site can be reordered, edited or filtered for a visitor.
impl Clone for Lookup {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl Site {
    pub(super) fn by_id(&self, id: u32) -> Option<&Page> {
        let positions = self.lookup.positions.get_or_init(|| {
            self.pages
                .iter()
                .enumerate()
                .map(|(i, p)| (p.id, i))
                .collect()
        });
        if let Some(p) = positions
            .get(&id)
            .and_then(|i| self.pages.get(*i))
            .filter(|p| p.id == id)
        {
            return Some(p);
        }
        // Draft mutations may have appended or moved pages before validation.
        if self.lookup.routes.is_some() {
            return None;
        }
        self.pages.iter().find(|p| p.id == id)
    }

    pub(crate) fn update_routes(&mut self, old: &Site) {
        if old.lookup.routes.is_some()
            && self.contexts == old.contexts
            && self.pages.len() == old.pages.len()
            && self.pages.iter().zip(&old.pages).all(|(p, q)| {
                std::sync::Arc::ptr_eq(&p.0, &q.0)
                    || (p.id == q.id
                        && p.parent == q.parent
                        && p.slug == q.slug
                        && p.format == q.format
                        && p.suffix == q.suffix
                        && p.domain == q.domain
                        && p.published == q.published
                        && p.deleted == q.deleted
                        && p.start == q.start
                        && p.end == q.end
                        && p.audience == q.audience
                        && p.resource == q.resource)
            })
        {
            self.lookup.routes.clone_from(&old.lookup.routes);
            self.lookup.stable = old.lookup.stable;
            self.lookup.links.clone_from(&old.lookup.links);
        } else {
            self.prepare_routes()
        }
    }
    pub(crate) fn prepare_routes(&mut self) {
        self.lookup.positions.take();
        self.lookup.links = Default::default();
        self.lookup.routes = Some(std::sync::Arc::new(
            self.pages
                .iter()
                .filter_map(|p| self.path(p, true).map(|path| (path, p.id)))
                .collect(),
        ));
        self.lookup.stable = self
            .pages
            .iter()
            .all(|p| p.start == 0 && p.end == 0 && p.audience.is_empty());
    }

    fn build_links(&self) -> Value {
        Value::Object(
            self.pages
                .iter()
                .filter_map(|p| {
                    self.visible_url(p)
                        .map(|path| (p.id.to_string(), Value::String(path)))
                })
                .collect(),
        )
    }

    pub(super) fn link_table(&self) -> std::borrow::Cow<'_, Value> {
        if self.lookup.stable {
            return std::borrow::Cow::Borrowed(
                self.lookup.links.get_or_init(|| self.build_links()),
            );
        }
        std::borrow::Cow::Owned(self.build_links())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unchanged_routes_and_visibility_share_indexes() {
        let mut old: Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
        old.prepare_routes();
        let mut next = old.clone();
        next.pages[1].content = "different".into();
        next.update_routes(&old);
        assert!(std::ptr::eq(
            old.link_table().as_ref(),
            next.link_table().as_ref()
        ));
        let mut hidden = next.clone();
        hidden.pages[1].published = false;
        hidden.update_routes(&next);
        assert!(hidden.link_table()["2"].is_null());
        assert!(!old.link_table()["2"].is_null());
    }
    #[test]
    fn snapshot_lookup_respects_moves_and_visibility() {
        let mut s: Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
        s.prepare_routes();
        assert_eq!(s.find("/routes/pines").unwrap().id, 4);
        assert!(s.link_table()["5"].is_null());
        let mut next = s.clone();
        let _ = next.by_id(4);
        next.pages.swap(1, 3);
        next.pages[1].parent = 2;
        next.pages[1].audience = vec!["staff".into()];
        assert!(next.validate().is_ok());
        next.prepare_routes();
        assert!(next.find("/routes/pines").is_none());
        assert_eq!(next.link_table()["4"], "/about/pines");
        assert!(next.public_view(None).link_table()["4"].is_null());
        assert_eq!(s.link_table()["4"], "/routes/pines");
    }
}
