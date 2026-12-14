use std::collections::BTreeMap;

pub type Params = BTreeMap<String, String>;

// Delimiters in quoted modifier values aren't part of the surrounding tag.
fn split(s: &str, separator: char) -> Vec<&str> {
    let mut quoted = false;
    s.split(|c| {
        if c == '`' {
            quoted = !quoted
        };
        !quoted && c == separator
    })
    .collect()
}

pub fn parse(input: &str) -> (&str, Vec<&str>, Params) {
    let parts = split(input, '?');
    let mut segments = split(parts[0], ':');
    let name = segments.remove(0).trim().trim_start_matches('!');
    let mut args = Params::new();
    if let Some(raw) = parts.get(1) {
        for arg in split(raw, '&') {
            if let Some((key, value)) = arg.trim().split_once('=') {
                args.insert(
                    key.trim().to_owned(),
                    value.trim().trim_matches('`').to_owned(),
                );
            }
        }
    }
    (name, segments, args)
}

pub fn filter(mut value: String, filters: &[&str]) -> Result<String, &'static str> {
    let mut condition = None;
    for expr in filters {
        let (op, arg) = expr.split_once('=').unwrap_or((expr, ""));
        let arg = arg.trim().trim_matches('`');
        match op.trim() {
            "upper" | "uppercase" => value = value.to_uppercase(),
            "lower" | "lowercase" => value = value.to_lowercase(),
            "trim" => value = value.trim().into(),
            "strlen" | "length" => value = value.chars().count().to_string(),
            "limit" | "ellipsis" => {
                value = value
                    .chars()
                    .take(arg.parse().map_err(|_| "Invalid limit")?)
                    .collect()
            }
            "default" | "empty" => {
                if value.is_empty() {
                    value = arg.into()
                }
            }
            "notempty" => {
                if !value.is_empty() {
                    value = arg.into()
                }
            }
            "prepend" => value.insert_str(0, arg),
            "append" => value.push_str(arg),
            "replace" => {
                let (from, to) = arg.split_once("==").ok_or("Expected from==to")?;
                if from.is_empty()
                    || value.matches(from).count().saturating_mul(to.len()) > 4_000_000
                {
                    return Err("Replacement limit");
                }
                value = value.replace(from, to);
            }
            "eq" | "is" => condition = Some(value == arg),
            "ne" | "isnot" => condition = Some(value != arg),
            "contains" => condition = Some(value.contains(arg)),
            "then" => {
                if condition.unwrap_or(!value.is_empty()) {
                    value = arg.into()
                }
            }
            "else" => {
                if !condition.unwrap_or(!value.is_empty()) {
                    value = arg.into()
                }
            }
            "htmlent" | "escape" => {} // Escaped once by the caller.
            _ => return Err("Unknown output modifier"),
        }
        if value.len() > 4_000_000 {
            return Err("Modifier output limit");
        }
    }
    Ok(value)
}
