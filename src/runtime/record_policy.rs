//! Generic counterpart of the generated native record policy.
use crate::core::Model;
use std::collections::BTreeMap;
pub fn matches(_: &BTreeMap<String, Model>) -> bool {
    true
}
pub fn valid(_name: &str, model: &Model, values: &BTreeMap<String, serde_json::Value>) -> bool {
    values.keys().all(|k| model.fields.contains_key(k))
        && model.fields.iter().all(|(k, f)| {
            let Some(v) = values.get(k) else {
                return !f.required;
            };
            match f.kind.as_str() {
                "boolean" => v.is_boolean(),
                "integer" => v
                    .as_i64()
                    .is_some_and(|n| n.unsigned_abs() <= 9_007_199_254_740_991),
                "text" => v.as_str().is_some_and(|s| {
                    s.len() <= 4096 && !s.contains('\0') && (!f.required || !s.trim().is_empty())
                }),
                "choice" => v.as_str().is_some_and(|s| f.options.iter().any(|o| o == s)),
                _ => false,
            }
        })
}
