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
#[cfg(test)]
mod tests {
    use crate::tags::filter;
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
