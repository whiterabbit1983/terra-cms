//! Compare the sets of values accepted by the signed record validators.
//! This is deliberately stricter than checking the current rows of one database.
use crate::sealed::Model;
use std::collections::{BTreeMap, BTreeSet};

type Models = BTreeMap<String, Model>;
pub(super) struct Review {
    pub incompatible: Vec<String>,
    pub exposed: Vec<String>,
    pub reversible: bool,
}
fn rejected(old: &Models, new: &Models) -> Vec<String> {
    let mut errors = Vec::new();
    for (name, prior) in old {
        let Some(next) = new.get(name) else {
            errors.push(format!("{name}: model removed"));
            continue;
        };
        for (key, f) in &prior.fields {
            let Some(g) = next.fields.get(key) else {
                errors.push(format!("{name}.{key}: field removed"));
                continue;
            };
            let reason = if f.kind != g.kind {
                "type changed"
            } else if !f.required && g.required {
                "now required"
            } else if f.options.iter().any(|v| !g.options.contains(v)) {
                "choice removed"
            } else {
                continue;
            };
            errors.push(format!("{name}.{key}: {reason}"));
        }
        for (key, f) in &next.fields {
            if f.required && !prior.fields.contains_key(key) {
                errors.push(format!("{name}.{key}: new required field"));
            }
        }
    }
    errors
}
fn public(models: &Models) -> BTreeSet<String> {
    models
        .iter()
        .flat_map(|(name, m)| {
            m.view
                .iter()
                .map(move |col| format!("{name}.{}", col.field))
        })
        .collect()
}
pub(super) fn review(old: &Models, new: &Models) -> Review {
    let incompatible = rejected(old, new);
    let prior = public(old);
    let next = public(new);
    let reversible = incompatible.is_empty() && rejected(new, old).is_empty() && prior == next;
    Review {
        incompatible,
        exposed: next.difference(&prior).cloned().collect(),
        reversible,
    }
}

#[test]
fn widening_and_projection_are_directional() {
    fn models(options: &[&str], required: bool, view: bool) -> Models {
        let columns = if view {
            serde_json::json!([{"field":"kind","tag":"p"}])
        } else {
            serde_json::json!([])
        };
        serde_json::from_value(serde_json::json!({"event":{"fields":{"kind":{"kind":"choice","options":options,"required":required}},"view":columns}})).unwrap()
    }
    let small = models(&["a"], true, false);
    let wide = models(&["b", "a"], false, false);
    let visible = models(&["a", "b"], false, true);
    assert!(review(&wide, &models(&["a", "b"], false, false)).reversible);
    assert!(review(&small, &wide).incompatible.is_empty());
    assert!(!review(&small, &wide).reversible);
    assert!(!review(&wide, &small).incompatible.is_empty());
    assert!(
        !review(&wide, &models(&["a"], false, false))
            .incompatible
            .is_empty()
    );
    assert_eq!(review(&wide, &visible).exposed, ["event.kind"]);
    assert!(!review(&visible, &wide).reversible);
}
