use std::collections::BTreeMap;

mod format;

pub type Params = BTreeMap<String, String>;

// Track nested scalar tokens before splitting parameters. Never parse field values as source.
pub fn take(src: &str) -> Option<(&str, &str)> {
    let mut level = 0;
    let mut offset = 0;
    let bytes = src.as_bytes();
    while offset + 1 < bytes.len() {
        match &bytes[offset..offset + 2] {
            b"[[" => {
                level += 1;
                offset += 2
            }
            b"]]" if level == 0 => return Some((&src[..offset], &src[offset + 2..])),
            b"]]" => {
                level -= 1;
                offset += 2
            }
            _ => offset += 1,
        }
    }
    None
}

// Delimiters in quoted modifier values aren't part of the surrounding tag.
fn split(s: &str, separator: char) -> Vec<&str> {
    let mut quoted = false;
    let mut parts = vec![];
    let mut start = 0;
    let mut depth = 0;
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if matches!(c, '[' | ']') && chars.peek().is_some_and(|(_, next)| *next == c) {
            if c == '[' {
                depth += 1
            } else if depth > 0 {
                depth -= 1
            }
            chars.next();
        } else if depth == 0 {
            if c == '`' {
                quoted = !quoted
            }
            if !quoted && c == separator {
                parts.push(&s[start..i]);
                start = i + c.len_utf8()
            }
        }
    }
    parts.push(&s[start..]);
    parts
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

/// Consume an optional declaration at the start of a chunk. Extra projection
/// keys are allowed, so the same chunk can also serve as a listing row.
pub fn typed_body<'a>(source: &'a str, params: &Params) -> Result<&'a str, &'static str> {
    let Some(raw) = source.strip_prefix("[[Params?") else {
        return Ok(source);
    };
    let (signature, body) = take(raw).ok_or("Unclosed Params")?;
    if signature.len() > 4096 {
        return Err("Params too long");
    }
    let (_, _, spec) = parse(&format!("Params?{signature}"));
    if spec.is_empty() || spec.len() > 32 {
        return Err("Expected 1..32 parameters");
    }
    for (key, kind) in spec {
        let optional = kind.ends_with('?');
        let kind = kind.strip_suffix('?').unwrap_or(&kind);
        if !matches!(kind, "text" | "integer" | "number" | "bool" | "id" | "date") {
            return Err("Unknown parameter type");
        }
        let Some(value) = params.get(&key) else {
            if optional {
                continue;
            }
            return Err("Missing required chunk parameter");
        };
        if !match kind {
            "text" => value.len() <= 64000,
            "integer" => value.parse::<i64>().is_ok(),
            "number" => value.parse::<f64>().is_ok_and(f64::is_finite),
            "bool" => matches!(value.as_str(), "0" | "1"),
            "id" => value.parse::<u32>().is_ok_and(|id| id != 0),
            "date" => crate::site::valid_date(value),
            _ => false,
        } {
            return Err("Invalid chunk parameter");
        }
    }
    Ok(body)
}
pub fn properties(source: &str, explicit: &mut Params) -> Result<(), &'static str> {
    let bad = "Expected a Properties declaration";
    if source.len() > 16384 {
        return Err("Property set too long");
    }
    let raw = source.trim().strip_prefix("[[Properties?").ok_or(bad)?;
    let (declaration, tail) = take(raw).ok_or(bad)?;
    let (_, _, defaults) = parse(&format!("Properties?{declaration}"));
    if !tail.is_empty() || defaults.is_empty() || defaults.len() > 32 {
        return Err(bad);
    }
    for (key, value) in defaults {
        explicit.entry(key).or_insert(value);
    }
    Ok(())
}
pub fn condition(args: &Params) -> Result<bool, &'static str> {
    let check = |suffix: &str| -> Result<bool, &'static str> {
        let value = &args[&format!("value{suffix}")];
        let expected = args.get(&format!("is{suffix}"));
        let op = args
            .get(&format!("op{suffix}"))
            .map(String::as_str)
            .unwrap_or(if expected.is_some() { "eq" } else { "truthy" });
        if op == "truthy" {
            return Ok(!value.is_empty() && value != "0");
        }
        let rhs = expected.ok_or("Missing comparison operand")?;
        let numeric = |s: &str| {
            s.parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or("Expected finite number")
        };
        Ok(match op {
            "eq" => value == rhs,
            "ne" => value != rhs,
            "contains" => value.contains(rhs),
            "in" => rhs.split('|').any(|v| v == value),
            "lt" => numeric(value)? < numeric(rhs)?,
            "gt" => numeric(value)? > numeric(rhs)?,
            "lte" => numeric(value)? <= numeric(rhs)?,
            "gte" => numeric(value)? >= numeric(rhs)?,
            _ => return Err("Unknown comparison"),
        })
    };
    let mut yes = check("")?;
    if args.contains_key("value2") {
        let other = check("2")?;
        yes = match args.get("logic").map(String::as_str) {
            None | Some("and") => yes && other,
            Some("or") => yes || other,
            Some("xor") => yes ^ other,
            _ => return Err("Unknown logic"),
        };
    }
    Ok(yes ^ args.get("negate").is_some_and(|s| s == "1"))
}

pub fn filter(mut value: String, filters: &[&str]) -> Result<String, &'static str> {
    let mut condition = None;
    for expr in filters {
        let (op, arg) = expr.split_once('=').unwrap_or((expr, ""));
        let arg = arg.trim().trim_matches('`');
        match op.trim() {
            "upper" | "uppercase" => value = value.to_uppercase(),
            "lower" | "lowercase" => value = value.to_lowercase(),
            "number" | "money" => value = format::decimal(&value, arg, op.trim() == "money")?,
            "excerpt" => value = format::excerpt(&value, arg)?,
            "date" => value = format::date(&value, arg)?,
            "ucfirst" => value = format::first(&value),
            "collapse" => value = format::collapse(&value),
            "words" => value = value.split_whitespace().count().to_string(),
            "slice" => value = format::slice(&value, arg)?,
            "startswith" => condition = Some(value.starts_with(arg)),
            "endswith" => condition = Some(value.ends_with(arg)),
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
