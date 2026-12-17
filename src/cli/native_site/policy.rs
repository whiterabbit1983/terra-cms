//! Emit bounded Rust predicates, never project code or raw field values.
//! Names are validated ASCII identifiers, choice strings stay in signed data.
use crate::sealed::{Features, hash};
use anyhow::Result;
use std::fmt::Write;

pub(super) fn generate(features: &Features) -> Result<String> {
    features.validate()?;
    let digest = hash(&serde_json::to_vec(&features.models)?);
    let mut out = format!(
        r#"
use crate::core::Model;
use std::collections::BTreeMap;
pub fn matches(models:&BTreeMap<String,Model>)->bool{{
    serde_json::to_vec(models).is_ok_and(|bytes| crate::core::hash(&bytes)=="{digest}")
}}
pub fn valid(name:&str,_model:&Model,_values:&BTreeMap<String,serde_json::Value>)->bool{{
    match name {{
"#
    );
    for (name, model) in &features.models {
        writeln!(out, "{name:?} => {{ let mut count=0usize;")?;
        for (key, f) in &model.fields {
            let predicate = match f.kind.as_str() {
                "boolean" => "v.is_boolean()".to_owned(),
                "integer" => {
                    "v.as_i64().is_some_and(|n| n.unsigned_abs() <= 9_007_199_254_740_991)"
                        .to_owned()
                }
                "text" => format!(
                    r"v.as_str().is_some_and(|s| s.len()<=4096 && !s.contains('\0') && ({} || !s.trim().is_empty()))",
                    !f.required
                ),
                "choice" => format!(
                    "v.as_str().is_some_and(|s| _model.fields[{key:?}].options.iter().any(|o| o==s))"
                ),
                _ => anyhow::bail!("Unknown record field type"),
            };
            writeln!(
                out,
                "if let Some(v)=_values.get({key:?}) {{ if !({predicate}) {{return false;}} count+=1; }}"
            )?;
            if f.required {
                out.push_str("else { return false; }\n");
            }
        }
        out.push_str("count==_values.len() },\n");
    }
    out.push_str("_=>false,\n}}\n");
    Ok(out)
}

#[test]
fn no_project_expressions_in_source() {
    let mut f:Features=serde_json::from_value(serde_json::json!({"models":{"book":{"fields":{"value":{"kind":"choice","options":["not_source!()"]}}}}})).unwrap();
    assert!(!generate(&f).unwrap().contains("not_source"));
    let model = f.models.remove("book").unwrap();
    f.models.insert("bad-name!".into(), model);
    assert!(generate(&f).is_err());
}
