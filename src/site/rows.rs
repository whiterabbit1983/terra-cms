use super::{BTreeMap, Fields, Variable};

fn valid_widths(s: &str) -> bool {
    let mut last = 0;
    s.len() <= 14
        && s.split(',').count() <= 3
        && s.split(',').all(|part| {
            let Ok(w) = part.parse::<u32>() else {
                return false;
            };
            if w <= last || w > 1440 || part != w.to_string() {
                return false;
            }
            last = w;
            true
        })
}
pub(crate) fn group_style(row: &super::Fields) -> Option<String> {
    let mut out = String::new();
    for (key, value) in row {
        let css = match (key.as_str(), value.as_str()) {
            ("children" | "type" | "idx", _) => continue,
            ("phone" | "tablet" | "desktop", "hide") => continue,
            ("padding", "small") => "padding:0.5rem;",
            ("padding", "medium") => "padding:1.5rem;",
            ("padding", "large") => "padding:3rem;",
            ("width", "article") => "max-width:48rem;margin-inline:auto;",
            ("width", "wide") => "max-width:76rem;margin-inline:auto;",
            ("align", "left") => "text-align:left;",
            ("align", "center") => "text-align:center;",
            ("align", "right") => "text-align:right;",
            ("background", color)
                if color.len() == 7
                    && color.starts_with('#')
                    && color[1..].bytes().all(|c| c.is_ascii_hexdigit()) =>
            {
                out.push_str(&format!("background-color:{color};"));
                continue;
            }
            _ => return None,
        };
        out.push_str(css)
    }
    Some(out)
}
impl super::Site {
    pub(super) fn resolved_rows(
        &self,
        name: &str,
        tv: &Variable,
        value: &str,
    ) -> Option<Vec<Fields>> {
        if tv.kind != "blocks" || value.is_empty() {
            return tv.rows(value);
        }
        if value.len() > 256_000 {
            return None;
        }
        let entries: Vec<Fields> = serde_json::from_str(value).ok()?;
        if entries.len() > 100 {
            return None;
        }
        let mut output = Vec::new();
        let mut budget = 256_000usize;
        for item in entries {
            if item.get("type")? == "@shared" {
                let set = self.block_library.get(item.get("name")?)?;
                if item.len() != 2 || set.field != name {
                    return None;
                }
                budget = budget.checked_sub(set.data.len())?;
                output.extend(serde_json::from_str::<Vec<Fields>>(&set.data).ok()?);
            } else {
                output.push(item)
            }
        }
        tv.rows(&serde_json::to_string(&output).ok()?)
    }
}
impl Variable {
    pub(super) fn sections(&self) -> Option<BTreeMap<&str, BTreeMap<&str, Variable>>> {
        let mut sections = BTreeMap::new();
        if self.options.len() > 24 {
            return None;
        }
        for spec in &self.options {
            let (name, fields) = spec.split_once('=')?;
            if name.is_empty()
                || name.len() > 64
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || matches!(
                    name,
                    "heading"
                        | "paragraph"
                        | "image"
                        | "quote"
                        | "columns"
                        | "constructor"
                        | "prototype"
                        | "__proto__"
                )
            {
                return None;
            }
            let mut columns = BTreeMap::new();
            for entry in fields.split(',') {
                let (key, kind) = entry.split_once(':').unwrap_or((entry, "text"));
                if key == "type" || !Self::valid_column(key, kind) || columns.contains_key(key) {
                    return None;
                }
                columns.insert(
                    key,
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
            if columns.len() > 16 || sections.insert(name, columns).is_some() {
                return None;
            }
        }
        Some(sections)
    }
    fn valid_column(name: &str, kind: &str) -> bool {
        !name.is_empty()
            && name.len() <= 64
            && !matches!(name, "idx" | "__proto__" | "constructor" | "prototype")
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            && matches!(
                kind,
                "text" | "textarea" | "number" | "checkbox" | "date" | "time" | "color" | "image"
            )
    }
    pub(super) fn columns(&self) -> Option<BTreeMap<&str, Variable>> {
        if !(1..=16).contains(&self.options.len()) {
            return None;
        }
        let mut columns = BTreeMap::new();
        for spec in &self.options {
            let (name, kind) = spec.split_once(':').unwrap_or((spec, "text"));
            if !Self::valid_column(name, kind) || columns.contains_key(name) {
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
        self.rows_at(value, 0, &mut 100)
    }

    fn rows_at(&self, value: &str, depth: usize, remaining: &mut usize) -> Option<Vec<Fields>> {
        if value.is_empty() {
            return Some(vec![]);
        }
        if value.len() > 256_000 {
            return None;
        }
        if self.kind == "blocks" {
            let rows: Vec<Fields> = serde_json::from_str(value).ok()?;
            *remaining = remaining.checked_sub(rows.len())?;
            let sections = self.sections()?;
            for row in &rows {
                match row.get("type")?.as_str() {
                    "@section" | "@container" if depth < 2 => {
                        if row.contains_key("idx") {
                            return None;
                        }
                        group_style(row)?;
                        self.rows_at(row.get("children")?, depth + 1, remaining)?;
                    }
                    "columns" if depth < 2 && (3..=4).contains(&row.len()) => {
                        for key in ["left", "right", "third"].iter().take(row.len() - 1) {
                            self.rows_at(row.get(*key)?, depth + 1, remaining)?;
                        }
                    }
                    "heading" | "paragraph" | "quote"
                        if row.len() == 2 && !row.get("text")?.trim().is_empty() => {}
                    "image"
                        if (row.len() == 3
                            || row.len() == 4 && valid_widths(row.get("widths")?))
                            && row.contains_key("alt")
                            && row
                                .get("photo")?
                                .strip_prefix("/media/")?
                                .parse::<u64>()
                                .is_ok() => {}
                    name => {
                        let schema = sections.get(name)?;
                        if row.iter().any(|(key, value)| {
                            key != "type"
                                && !schema
                                    .get(key.as_str())
                                    .is_some_and(|field| field.accepts(value))
                        }) {
                            return None;
                        }
                    }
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
