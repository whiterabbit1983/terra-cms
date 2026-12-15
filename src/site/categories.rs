use super::Site;
use serde_json::{Value, json};

impl Site {
    pub(super) fn validate_category_access(&self) -> Result<(), &'static str> {
        for (category, rules) in &self.category_access {
            if !self.category_parents.contains_key(category)
                && !self.categories.values().any(|c| c == category)
            {
                return Err("Категория правила доступа не найдена.");
            }
            for (role, mode) in rules {
                if !(matches!(role.as_str(), "editor" | "viewer") || self.has_role(role))
                    || !matches!(mode.as_str(), "deny" | "read" | "edit")
                    || mode == "edit" && role != "editor" && !self.policy(role, "edit")
                {
                    return Err(
                        "Проверьте роль и разрешение категории. Для правки требуется право edit.",
                    );
                }
            }
        }
        Ok(())
    }

    // Only called on a committed, validated tree. The closest explicit rule wins.
    pub(super) fn mode(&self, reference: &str, role: &str) -> &'static str {
        let mut current = self.categories.get(reference);
        while let Some(category) = current {
            if let Some(mode) = self.category_access.get(category).and_then(|r| r.get(role)) {
                return match mode.as_str() {
                    "deny" => "deny",
                    "edit"
                        if !self.element_files.contains_key(reference)
                            && (reference.starts_with("chunks:")
                                || reference.starts_with("templates:")) =>
                    {
                        "edit"
                    }
                    _ => "read",
                };
            }
            current = self.category_parents.get(category);
        }
        "read"
    }

    pub(super) fn mask_sources(&self, role: &str, view: &mut Value) {
        if role == "admin" {
            return;
        }
        view["context_settings"] = json!({});
        let mut access = json!({});
        for reference in self.categories.keys() {
            let (kind, key) = reference.split_once(':').unwrap();
            let mode = self.mode(reference, role);
            if mode == "deny" {
                view[kind][key] = json!("");
            } else {
                access[reference] = json!(mode);
            }
        }
        view["element_access"] = access;
    }

    pub fn restore_sources(&self, next: &mut Self, role: &str) -> bool {
        if !next.context_settings.is_empty() {
            return false;
        }
        next.context_settings.clone_from(&self.context_settings);
        for reference in self.categories.keys() {
            if self.mode(reference, role) != "deny" {
                continue;
            }
            let (kind, key) = reference.split_once(':').unwrap();
            let (source, target) = match kind {
                "templates" => (&self.templates, &mut next.templates),
                "chunks" => (&self.chunks, &mut next.chunks),
                "snippets" => (&self.snippets, &mut next.snippets),
                "plugins" => (&self.plugins, &mut next.plugins),
                "settings" => (&self.settings, &mut next.settings),
                _ => return false,
            };
            let Some(value) = target.get_mut(key) else {
                return false;
            };
            if !value.is_empty() {
                return false;
            }
            value.clone_from(&source[key]);
        }
        self.allowed_elements(next, role)
    }

    pub(super) fn allowed_elements(&self, next: &Self, role: &str) -> bool {
        self.same_configuration(next)
            && [
                ("templates", &self.templates, &next.templates),
                ("chunks", &self.chunks, &next.chunks),
            ]
            .into_iter()
            .all(|(kind, a, b)| {
                a.len() == b.len()
                    && a.iter().all(|(key, value)| {
                        b.get(key).is_some_and(|new| {
                            new == value || self.mode(&format!("{kind}:{key}"), role) == "edit"
                        })
                    })
            })
    }
}
