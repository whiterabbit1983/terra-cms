use super::Site;
use std::collections::{BTreeMap, HashMap};

type Events = Vec<(&'static str, String)>;

fn changed<V: PartialEq>(
    events: &mut Events,
    kind: &'static str,
    a: &BTreeMap<String, V>,
    b: &BTreeMap<String, V>,
) {
    for key in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
        if a.get(key) != b.get(key) {
            let op = if !a.contains_key(key) {
                "+"
            } else if !b.contains_key(key) {
                "-"
            } else {
                "~"
            };
            events.push((kind, format!("{op} {key}")));
        }
    }
}

impl Site {
    pub fn audit_changes(&self, next: &Site) -> Events {
        let mut events = Events::new();
        if self.community != next.community {
            events.push(("element.community", "Account".into()))
        }
        if self.slug_rules != next.slug_rules {
            events.push(("element.slug_rules", "URL".into()))
        }
        let mut previous: HashMap<_, _> = self.pages.iter().map(|p| (p.id, p)).collect();
        for p in &next.pages {
            let target = format!("#{}", p.id);
            let Some(old) = previous.remove(&p.id) else {
                events.push(("resource.create", target));
                continue;
            };
            if p == old {
                continue;
            }
            let mut add = |event| events.push((event, target.clone()));
            if old.audience != p.audience {
                add("access.audience")
            }
            if old.deleted != p.deleted {
                add(if p.deleted {
                    "resource.trash"
                } else {
                    "resource.restore"
                })
            }
            if old.published != p.published {
                add(if p.published {
                    "resource.publish"
                } else {
                    "resource.unpublish"
                })
            }
            if old.parent != p.parent || old.slug != p.slug || old.domain != p.domain {
                add("resource.move")
            }
            if old.seo != p.seo {
                add("resource.seo")
            }
            if old.content != p.content
                || old.title != p.title
                || old.template != p.template
                || old.fields != p.fields
                || old.menu != p.menu
                || old.lang != p.lang
                || old.resource != p.resource
                || old.start != p.start
                || old.end != p.end
            {
                add("resource.update")
            }
        }
        for id in previous.keys() {
            events.push(("resource.purge", format!("#{id}")))
        }
        if self.pages.len() == next.pages.len()
            && previous.is_empty()
            && self
                .pages
                .iter()
                .map(|p| p.id)
                .ne(next.pages.iter().map(|p| p.id))
        {
            events.push(("resource.reorder", "tree".into()))
        }
        changed(&mut events, "access.policy", &self.policies, &next.policies);
        changed(&mut events, "access.group", &self.groups, &next.groups);
        changed(
            &mut events,
            "access.workspace",
            &self.workspaces,
            &next.workspaces,
        );
        changed(
            &mut events,
            "access.dashboard",
            &self.dashboards,
            &next.dashboards,
        );
        changed(
            &mut events,
            "element.setting_spec",
            &self.setting_specs,
            &next.setting_specs,
        );
        changed(
            &mut events,
            "element.crop",
            &self.crop_presets,
            &next.crop_presets,
        );
        changed(
            &mut events,
            "access.object",
            &self.object_denials,
            &next.object_denials,
        );
        changed(&mut events, "element.theme", &self.themes, &next.themes);
        changed(&mut events, "element.model", &self.models, &next.models);
        changed(
            &mut events,
            "element.blocks",
            &self.block_library,
            &next.block_library,
        );
        changed(
            &mut events,
            "element.webform",
            &self.webforms,
            &next.webforms,
        );
        changed(
            &mut events,
            "element.crawler",
            &self.crawlers,
            &next.crawlers,
        );
        changed(&mut events, "element.site", &self.contexts, &next.contexts);
        changed(&mut events, "access.form", &self.forms, &next.forms);
        changed(
            &mut events,
            "element.template",
            &self.templates,
            &next.templates,
        );
        changed(&mut events, "element.chunk", &self.chunks, &next.chunks);
        changed(&mut events, "element.plugin", &self.plugins, &next.plugins);
        changed(
            &mut events,
            "element.snippet",
            &self.snippets,
            &next.snippets,
        );
        changed(
            &mut events,
            "element.setting",
            &self.settings,
            &next.settings,
        );
        changed(
            &mut events,
            "element.variable",
            &self.variables,
            &next.variables,
        );
        changed(
            &mut events,
            "element.category",
            &self.categories,
            &next.categories,
        );
        changed(
            &mut events,
            "element.folder",
            &self.category_parents,
            &next.category_parents,
        );
        changed(
            &mut events,
            "access.category",
            &self.category_access,
            &next.category_access,
        );
        changed(
            &mut events,
            "element.context",
            &self.context_settings,
            &next.context_settings,
        );
        changed(
            &mut events,
            "element.dictionary",
            &self.dictionaries,
            &next.dictionaries,
        );
        changed(
            &mut events,
            "element.file",
            &self.element_files,
            &next.element_files,
        );
        changed(
            &mut events,
            "element.redirect",
            &self.redirects,
            &next.redirects,
        );
        changed(
            &mut events,
            "element.error_page",
            &self.error_pages,
            &next.error_pages,
        );
        events
    }
}
