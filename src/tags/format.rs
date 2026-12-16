pub(super) fn first(value: &str) -> String {
    let mut chars = value.chars();
    let Some(c) = chars.next() else {
        return String::new();
    };
    c.to_uppercase().chain(chars).collect()
}
pub(super) fn collapse(value: &str) -> String {
    let mut out = String::new();
    for word in value.split_whitespace() {
        if !out.is_empty() {
            out.push(' ')
        }
        out.push_str(word)
    }
    out
}
pub(super) fn slice(value: &str, arg: &str) -> Result<String, &'static str> {
    let (start, count) = arg.split_once(',').ok_or("Expected start,count")?;
    Ok(value
        .chars()
        .skip(start.parse().map_err(|_| "Invalid start")?)
        .take(count.parse().map_err(|_| "Invalid count")?)
        .collect())
}
pub(super) fn date(value: &str, pattern: &str) -> Result<String, &'static str> {
    use time::{Date, Month, OffsetDateTime};
    if value.is_empty() {
        return Ok(String::new());
    }
    if pattern.len() > 128 {
        return Err("Date pattern too long");
    }
    let invalid = "Expected Unix seconds or YYYY-MM-DD";
    let dt = if value.len() == 10
        && value.is_ascii()
        && value.as_bytes()[4] == b'-'
        && value.as_bytes()[7] == b'-'
    {
        let year = value[..4].parse::<i32>().map_err(|_| invalid)?;
        if year < 1
            || !value
                .bytes()
                .enumerate()
                .all(|(i, b)| matches!(i, 4 | 7) || b.is_ascii_digit())
        {
            return Err(invalid);
        }
        let month = Month::try_from(value[5..7].parse::<u8>().map_err(|_| invalid)?)
            .map_err(|_| invalid)?;
        Date::from_calendar_date(year, month, value[8..].parse().map_err(|_| invalid)?)
            .map_err(|_| invalid)?
            .midnight()
            .assume_utc()
    } else {
        OffsetDateTime::from_unix_timestamp(value.parse().map_err(|_| invalid)?)
            .map_err(|_| invalid)?
    };
    let mut out = String::new();
    let mut chars = if pattern.is_empty() {
        "%Y-%m-%d"
    } else {
        pattern
    }
    .chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        out.push_str(&match chars.next().ok_or("Incomplete date format")? {
            'Y' => format!("{:04}", dt.year()),
            'm' => format!("{:02}", dt.month() as u8),
            'd' => format!("{:02}", dt.day()),
            'H' => format!("{:02}", dt.hour()),
            'M' => format!("{:02}", dt.minute()),
            'S' => format!("{:02}", dt.second()),
            '%' => "%".into(),
            _ => return Err("Unknown date token"),
        });
    }
    Ok(out)
}
pub(super) fn decimal(value: &str, arg: &str, money: bool) -> Result<String, &'static str> {
    if value.is_empty() {
        return Ok(String::new());
    }
    let bad = "Invalid decimal, precision or currency";
    let (places, units) = if money {
        let (unit, places) = arg.split_once(',').unwrap_or((arg, "2"));
        if unit.len() != 3 || !unit.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(bad);
        }
        (places, unit)
    } else {
        (if arg.is_empty() { "0" } else { arg }, "")
    };
    let scale = places
        .parse::<usize>()
        .ok()
        .filter(|n| *n <= 6)
        .ok_or(bad)?;
    if value.len() > 64 {
        return Err(bad);
    }
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let (whole, frac) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if whole.is_empty()
        || unsigned.ends_with('.')
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(bad);
    }
    let mut digits = whole
        .bytes()
        .chain(frac.bytes().chain(std::iter::repeat(b'0')).take(scale))
        .collect::<Vec<_>>();
    if frac.as_bytes().get(scale).is_some_and(|b| *b >= b'5') {
        let mut carry = true;
        for d in digits.iter_mut().rev() {
            if *d == b'9' {
                *d = b'0'
            } else {
                *d += 1;
                carry = false;
                break;
            }
        }
        if carry {
            digits.insert(0, b'1')
        }
    }
    let end = digits.len() - scale;
    let start = digits[..end]
        .iter()
        .position(|b| *b != b'0')
        .unwrap_or(end - 1);
    let mut out = String::new();
    if value.starts_with('-') && digits.iter().any(|d| *d != b'0') {
        out.push('-')
    }
    for (i, d) in digits.iter().enumerate().skip(start) {
        if i == end {
            out.push('.')
        } else if i < end && i > start && (end - i).is_multiple_of(3) {
            out.push(' ')
        }
        out.push(*d as char)
    }
    if money {
        out.push(' ');
        out.push_str(units)
    }
    Ok(out)
}
pub(super) fn excerpt(value: &str, arg: &str) -> Result<String, &'static str> {
    let limit = if arg.is_empty() {
        160
    } else {
        arg.parse::<usize>()
            .ok()
            .filter(|n| (2..=2000).contains(n))
            .ok_or("Excerpt length 2..2000")?
    };
    if value.len() > 1_000_000 {
        return Err("Excerpt input too large");
    }
    // Only parse markup, not Terra tags. The renderer escapes the returned text.
    let mut source = String::new();
    for part in value.split_inclusive('>') {
        source.push_str(part);
        if [
            "</p>", "</li>", "<br>", "<br />", "</div>", "</h1>", "</h2>", "</h3>",
        ]
        .iter()
        .any(|tag| part.ends_with(tag))
        {
            source.push(' ')
        }
    }
    let plain = ammonia::Builder::new()
        .tags(Default::default())
        .clean(&source)
        .to_string();
    let text = collapse(
        &plain
            .replace("&nbsp;", " ")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    );
    if text.chars().nth(limit).is_none() {
        return Ok(text);
    }
    let prefix: String = text.chars().take(limit - 1).collect();
    let head = if text.chars().nth(limit - 1).is_some_and(char::is_whitespace) {
        prefix.as_str()
    } else {
        prefix.rsplit_once(' ').map_or(prefix.as_str(), |(s, _)| s)
    };
    Ok(format!("{}…", head.trim_end()))
}
#[cfg(test)]
mod tests {
    use crate::tags::filter;
    #[test]
    fn excerpt_filters() {
        assert_eq!(
            super::excerpt("<p>Мох &amp; чай</p><p>Лес</p>", "11").unwrap(),
            "Мох & чай…"
        );
        assert_eq!(
            super::excerpt("<b>A</b><script>hidden</script> &lt;x&gt;", "").unwrap(),
            "A <x>"
        );
        assert_eq!(super::excerpt("АБВГ", "3").unwrap(), "АБ…");
        assert!(super::excerpt("A", "0").is_err())
    }
    #[test]
    fn decimal_filters() {
        assert_eq!(
            super::decimal("-00999.995", "USD", true).unwrap(),
            "-1 000.00 USD"
        );
        assert_eq!(
            super::decimal("9007199254740993.5", "", false).unwrap(),
            "9 007 199 254 740 994"
        );
        assert_eq!(super::decimal("-0.0001", "2", false).unwrap(), "0.00");
        for bad in ["NaN", "1e4", "2,3", "-", "2."] {
            assert!(super::decimal(bad, "", false).is_err())
        }
    }
    #[test]
    fn date_filters() {
        assert_eq!(
            filter("3661".into(), &["date=`%d.%m.%Y %H:%M:%S`"]).unwrap(),
            "01.01.1970 01:01:01"
        );
        assert_eq!(super::date("2024-02-29", "").unwrap(), "2024-02-29");
        assert!(super::date("2023-02-29", "").is_err());
        assert!(super::date("0", "%Z").is_err());
    }
    #[test]
    fn text_filters() {
        assert_eq!(
            filter(
                " ёлка \n в лесу ".into(),
                &["collapse", "ucfirst", "slice=`0,6`"]
            )
            .unwrap(),
            "Ёлка в"
        );
        assert_eq!(
            filter(" a  b ".into(), &["words", "endswith=2", "then=yes"]).unwrap(),
            "yes"
        );
        assert!(filter("abc".into(), &["slice=3,-1"]).is_err());
    }
}
