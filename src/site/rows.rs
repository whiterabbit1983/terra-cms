use super::{BTreeMap, Fields, Variable};

impl Variable {
    pub(super) fn columns(&self) -> Option<BTreeMap<&str, Variable>> {
        if !(1..=16).contains(&self.options.len()) {
            return None;
        }
        let mut columns = BTreeMap::new();
        for spec in &self.options {
            let (name, kind) = spec.split_once(':').unwrap_or((spec, "text"));
            if name.is_empty()
                || name.len() > 64
                || matches!(name, "idx" | "__proto__" | "constructor" | "prototype")
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
                || !matches!(
                    kind,
                    "text"
                        | "textarea"
                        | "number"
                        | "checkbox"
                        | "date"
                        | "time"
                        | "color"
                        | "image"
                )
                || columns.contains_key(name)
            {
                return None;
            }
            columns.insert(
                name,
                Variable {
                    binding: String::new(),
                    output: String::new(),
                    template: String::new(),
                    kind: kind.into(),
                    options: vec![],
                    fallback: String::new(),
                },
            );
        }
        Some(columns)
    }

    pub(super) fn rows(&self, value: &str) -> Option<Vec<Fields>> {
        if value.is_empty() {
            return Some(vec![]);
        }
        if value.len() > 256_000 {
            return None;
        }
        if self.kind == "blocks" {
            let rows: Vec<Fields> = serde_json::from_str(value).ok()?;
            if rows.len() > 100 {
                return None;
            }
            for row in &rows {
                match row.get("type")?.as_str() {
                    "heading" | "paragraph" | "quote"
                        if row.len() == 2 && !row.get("text")?.trim().is_empty() => {}
                    "image"
                        if row.len() == 3
                            && row.contains_key("alt")
                            && row
                                .get("photo")?
                                .strip_prefix("/media/")?
                                .parse::<u64>()
                                .is_ok() => {}
                    _ => return None,
                }
            }
            return Some(rows);
        }
        if self.kind == "gallery" {
            let gallery = Self {
                binding: String::new(),
                output: String::new(),
                kind: "repeater".into(),
                template: String::new(),
                fallback: String::new(),
                options: vec!["photo:image".into(), "caption".into(), "alt".into()],
            };
            let rows = gallery.rows(value)?;
            return rows
                .iter()
                .all(|row| row.get("photo").is_some_and(|p| !p.is_empty()))
                .then_some(rows);
        }
        let columns = self.columns()?;
        let rows: Vec<Fields> = serde_json::from_str(value).ok()?;
        if rows.len() > 100
            || rows.iter().any(|row| {
                row.iter().any(|(key, value)| {
                    !columns
                        .get(key.as_str())
                        .is_some_and(|tv| tv.accepts(value))
                })
            })
        {
            return None;
        }
        Some(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeaters_check_schema_and_values() {
        let mut tv = Variable {
            binding: String::new(),
            output: String::new(),
            kind: "repeater".into(),
            template: String::new(),
            options: vec!["name".into(), "price:number".into()],
            fallback: String::new(),
        };
        assert!(tv.accepts(r#"[{"name":"Book","price":"25"}]"#));
        for bad in [
            r#"[{"other":"x"}]"#,
            r#"[{"price":"free"}]"#,
            r#"[{"name":5}]"#,
            "{}",
            "null",
        ] {
            assert!(!tv.accepts(bad))
        }
        tv.options.push("price:text".into());
        assert!(tv.columns().is_none());
    }
}
