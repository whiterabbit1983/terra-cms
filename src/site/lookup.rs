//! Derived indices never enter the database, snapshots or manager responses.
use super::{Page, Site};
use serde_json::Value;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Default, Clone)]
pub(super) struct Routes {
    base: std::sync::Arc<HashMap<String, u32>>,
    delta: HashMap<String, Option<u32>>,
}
impl Routes {
    pub(super) fn get(&self, path: &str) -> Option<&u32> {
        match self.delta.get(path) {
            Some(id) => id.as_ref(),
            None => self.base.get(path),
        }
    }
    pub(super) fn contains_key(&self, path: &str) -> bool {
        self.get(path).is_some()
    }
}
#[derive(Default)]
pub(super) struct Lookup {
    pub sources: tokio::sync::OnceCell<Option<super::references::Index>>,
    pub sources_saved: tokio::sync::OnceCell<()>,
    pub references: OnceLock<Option<super::table::References>>,
    pub(super) branches:
        std::sync::Mutex<HashMap<String, std::sync::Arc<super::management::BranchIndex>>>,
    pub(super) tv_index: std::sync::Mutex<super::table::TvIndex>,
    pub(super) grams: std::sync::Arc<OnceLock<Option<Vec<super::search::grams::Mask>>>>,
    pub(super) labels: OnceLock<Option<Vec<String>>>,
    positions: std::sync::Arc<OnceLock<HashMap<u32, usize>>>,
    pub routes: Option<Routes>,
    pub(super) domains: std::sync::Arc<std::collections::HashSet<String>>,
    menu: std::sync::Arc<OnceLock<Vec<usize>>>,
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
    pub(super) fn indexed_mut(&mut self, id: u32) -> &mut Page {
        let i = self.lookup.positions.get().unwrap()[&id];
        assert_eq!(self.pages[i].id, id);
        &mut self.pages[i]
    }
    pub(crate) fn by_id(&self, id: u32) -> Option<&Page> {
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

    pub(super) async fn with_source(
        self: &std::sync::Arc<Self>,
        id: u32,
    ) -> sqlx::Result<std::sync::Arc<Self>> {
        let Some(key) = self.deferred.get(&id) else {
            return Ok(self.clone());
        };
        let body = crate::db().document_body(key).await?;
        let i = self
            .lookup
            .positions
            .get()
            .and_then(|map| map.get(&id))
            .copied()
            .ok_or(sqlx::Error::RowNotFound)?;
        let mut next = (**self).clone();
        next.pages[i].content = body;
        std::sync::Arc::make_mut(&mut next.deferred).remove(&id);
        next.share_structure(self);
        Ok(std::sync::Arc::new(next))
    }
    fn share_structure(&mut self, old: &Self) {
        self.lookup.positions.clone_from(&old.lookup.positions);
        self.lookup.domains.clone_from(&old.lookup.domains);
        self.lookup.menu.clone_from(&old.lookup.menu);
        self.lookup.routes.clone_from(&old.lookup.routes);
        self.lookup.stable = old.lookup.stable;
        self.lookup.links.clone_from(&old.lookup.links);
    }

    // Only for the independently constructed replacement below; no caller
    // supplies an index or change mask.
    pub(super) fn replace_text(&self, page: &Page) -> Option<Self> {
        let old = self.by_id(page.id)?;
        if old.deleted
            || !matches!(old.resource, super::Resource::Document)
            || page.title.trim().is_empty()
            || page == old
            || self.deferred.contains_key(&page.id)
            || (page.id != 1 && !self.by_id(page.parent).is_some_and(|p| !p.deleted))
        {
            return None;
        }
        let mut edited = old.clone();
        edited.title.clone_from(&page.title);
        edited.content.clone_from(&page.content);
        if old.fields != page.fields {
            if !self.models.is_empty() {
                return None;
            }
            let mut changed = old
                .fields
                .keys()
                .chain(page.fields.keys())
                .filter(|k| old.fields.get(*k) != page.fields.get(*k));
            let key = changed.next()?;
            if changed.any(|k| k != key)
                || matches!(
                    key.as_str(),
                    "title" | "content" | "pagetitle" | "url" | "translation"
                )
            {
                return None;
            }
            let tv = self.variables.get(key)?;
            if !matches!(
                tv.kind.as_str(),
                "text"
                    | "textarea"
                    | "number"
                    | "checkbox"
                    | "date"
                    | "time"
                    | "color"
                    | "blocks"
                    | "gallery"
                    | "repeater"
            ) || (!tv.template.is_empty() && tv.template != old.template)
                || page.fields.get(key).is_some_and(|v| {
                    if tv.kind == "blocks" {
                        self.resolved_rows(key, tv, v).is_none()
                    } else {
                        !tv.accepts(v)
                    }
                })
            {
                return None;
            }
            edited.fields.clone_from(&page.fields);
        }
        if page.seo != old.seo {
            if &edited != old || page.validate_seo().is_err() {
                return None;
            }
            edited.seo.clone_from(&page.seo);
        }
        if &edited != page {
            return None;
        }
        let i = *self.lookup.positions.get()?.get(&page.id)?;
        if self.pages[i].id != page.id {
            return None;
        }
        let mut next = self.clone();
        next.pages[i] = edited;
        next.share_structure(self);
        next.update_single(self, old, page);
        Some(next)
    }
    pub(crate) fn update_routes(&mut self, old: &Site) {
        let mut renamed = None;
        if old.lookup.routes.is_some()
            && self.contexts == old.contexts
            && self.pages.len() == old.pages.len()
            && self.pages.iter().zip(&old.pages).all(|(p, q)| {
                std::sync::Arc::ptr_eq(&p.0, &q.0)
                    || (p.id == q.id
                        && ((p.parent == q.parent && p.slug == q.slug)
                            || (renamed.is_none() && p.id != 1 && p.domain.is_empty() && {
                                renamed = Some((p, q));
                                true
                            }))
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
            self.lookup.positions.clone_from(&old.lookup.positions);
            self.lookup.domains.clone_from(&old.lookup.domains);
            self.lookup.menu = Default::default();
            self.lookup.routes.clone_from(&old.lookup.routes);
            if let Some((new, _)) = renamed {
                // Bound both the overlay and temporary child storage. Wide,
                // unrelated sibling groups need at most one overflow marker.
                const LIMIT: usize = 4096;
                let mut branch = vec![new.id];
                if old.pages.iter().any(|p| p.parent == new.id) {
                    let mut children = HashMap::<u32, Vec<u32>>::new();
                    for p in &old.pages {
                        let siblings = children.entry(p.parent).or_default();
                        if siblings.len() < LIMIT {
                            siblings.push(p.id)
                        }
                    }
                    let mut i = 0;
                    while i < branch.len() && branch.len() <= LIMIT {
                        if let Some(ids) = children.remove(&branch[i]) {
                            branch.extend(ids)
                        }
                        i += 1
                    }
                }
                if self
                    .lookup
                    .routes
                    .as_ref()
                    .is_some_and(|r| r.delta.len() + 2 * branch.len() <= LIMIT * 2)
                {
                    let paths = branch
                        .into_iter()
                        .map(|id| {
                            Some((
                                old.path(old.by_id(id)?, true)?,
                                self.path(self.by_id(id)?, true)?,
                                id,
                            ))
                        })
                        .collect::<Option<Vec<_>>>();
                    if let (Some(paths), Some(routes)) = (paths, self.lookup.routes.as_mut()) {
                        for (from, _, _) in &paths {
                            routes.delta.insert(from.clone(), None);
                        }
                        for (_, to, id) in paths {
                            routes.delta.insert(to, Some(id));
                        }
                        self.lookup.links = Default::default();
                        self.lookup.stable = old.lookup.stable;
                        return;
                    }
                }
                self.prepare_routes();
                return;
            }
            self.lookup.stable = old.lookup.stable;
            self.lookup.links.clone_from(&old.lookup.links);
        } else {
            self.prepare_routes()
        }
    }
    pub(crate) fn prepare_routes(&mut self) {
        self.lookup.positions = Default::default();
        self.lookup.menu = Default::default();
        self.lookup.domains = std::sync::Arc::new(
            self.pages
                .iter()
                .filter(|p| !p.domain.is_empty())
                .map(|p| p.domain.clone())
                .collect(),
        );
        self.lookup.links = Default::default();
        self.lookup.routes = Some(Routes {
            delta: HashMap::new(),
            base: std::sync::Arc::new(
                self.pages
                    .iter()
                    .filter_map(|p| self.path(p, true).map(|path| (path, p.id)))
                    .collect(),
            ),
        });
        self.lookup.stable = self
            .pages
            .iter()
            .all(|p| p.start == 0 && p.end == 0 && p.audience.is_empty());
    }

    pub(super) fn menu_pages(&self) -> Box<dyn Iterator<Item = &Page> + '_> {
        if self.lookup.routes.is_none() {
            return Box::new(self.pages.iter().filter(|p| p.menu));
        }
        let positions = self.lookup.menu.get_or_init(|| {
            self.pages
                .iter()
                .enumerate()
                .filter_map(|(i, p)| p.menu.then_some(i))
                .collect()
        });
        Box::new(positions.iter().map(|&i| &self.pages[i]))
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
    fn independent_text_rejects_nonlocal_changes() {
        let mut old: Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
        old.prepare_routes();
        let mut page = old.pages[1].clone();
        page.title = "new".into();
        let next = old.replace_text(&page).unwrap();
        assert_eq!(next.find("/about").unwrap().title, "new");
        assert_eq!(
            old.audit_changes(&next),
            vec![("resource.update", "#2".to_string())]
        );
        page.published = false;
        assert!(old.replace_text(&page).is_none());
        let mut seo = old.pages[1].clone();
        seo.seo.title = "Updated".into();
        let local = old.replace_text(&seo).unwrap();
        assert_eq!(
            old.audit_changes(&local),
            vec![("resource.seo", "#2".to_string())]
        );
        seo.seo.title = "a".repeat(181);
        assert!(old.replace_text(&seo).is_none());
    }
    #[test]
    fn route_overlay_tracks_old_and_reused_slugs() {
        let mut old: Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
        old.prepare_routes();
        for (from, to) in [("pines", "other"), ("other", "pines")] {
            let mut next = old.clone();
            next.pages[3].slug = to.into();
            next.validate().unwrap();
            next.update_routes(&old);
            assert!(std::sync::Arc::ptr_eq(
                &old.lookup.routes.as_ref().unwrap().base,
                &next.lookup.routes.as_ref().unwrap().base
            ));
            assert!(next.find(&format!("/routes/{from}")).is_none());
            assert_eq!(next.find(&format!("/routes/{to}")).unwrap().id, 4);
            assert!(old.find(&format!("/routes/{from}")).is_some());
            old = next
        }
        let mut next = old.clone();
        next.pages[2].slug = "changed".into();
        next.update_routes(&old);
        assert_eq!(next.find("/changed/pines").unwrap().id, 4);
    }
    #[test]
    fn branch_move_reuses_base_and_replaces_descendant_paths() {
        let mut old: Site = serde_json::from_str(include_str!("../../demo.json")).unwrap();
        for id in 6..=1005 {
            let mut child = old.pages[3].clone();
            child.id = id;
            child.slug = format!("leaf{id}");
            old.pages.push(child);
        }
        old.prepare_routes();
        let mut next = old.clone();
        next.pages[2].parent = 2;
        next.validate().unwrap();
        next.update_routes(&old);
        assert!(std::sync::Arc::ptr_eq(
            &old.lookup.routes.as_ref().unwrap().base,
            &next.lookup.routes.as_ref().unwrap().base
        ));
        assert!(next.find("/routes/pines").is_none());
        for id in 6..=1005 {
            assert!(next.find(&format!("/routes/leaf{id}")).is_none());
            assert_eq!(
                next.find(&format!("/about/routes/leaf{id}")).unwrap().id,
                id
            );
        }
        assert_eq!(next.find("/about/routes/pines").unwrap().id, 4);
        assert_eq!(old.find("/routes/pines").unwrap().id, 4);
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
