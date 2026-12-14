use serde_json::Value;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

struct Renderer<'a> {
    data: &'a Value,
    out: String,
    budget: usize,
}

impl Renderer<'_> {
    fn push(&mut self, s: &str) -> Result<(), &'static str> {
        if self.out.len() + s.len() > 4_000_000 {
            return Err("output limit");
        }
        self.out.push_str(s);
        Ok(())
    }

    fn render(&mut self, mut src: &str, depth: usize) -> Result<(), &'static str> {
        if depth > 12 {
            return Err("chunk nesting limit");
        }
        let d = self.data;
        while let Some((before, rest)) = src.split_once("[[") {
            self.push(before)?;
            let Some((tag, tail)) = rest.split_once("]]") else {
                self.push("[[")?;
                return self.push(rest);
            };
            self.budget = self.budget.checked_sub(1).ok_or("tag limit")?;
            match tag.trim() {
                "*content" => self.push(d["html"].as_str().unwrap_or(""))?,
                "Menu" => {
                    if let Some(items) = d["menu"].as_array() {
                        for item in items {
                            let url = escape(item["url"].as_str().unwrap_or("/"));
                            let title = escape(item["title"].as_str().unwrap_or(""));
                            self.push(&format!(r#"<a href="{url}">{title}</a>"#))?;
                        }
                    }
                }
                t if t.starts_with('$') => {
                    if let Some(chunk) = d["chunks"][&t[1..]].as_str() {
                        self.render(chunk, depth + 1)?;
                    }
                }
                t if t.starts_with('*') => {
                    self.push(&escape(d["fields"][&t[1..]].as_str().unwrap_or("")))?;
                }
                _ => self.push(&format!("[[{tag}]]"))?,
            }
            src = tail;
        }
        self.push(src)
    }
}

pub fn run(data: &Value) -> Result<String, &'static str> {
    let mut r = Renderer {
        data,
        out: String::new(),
        budget: 4096,
    };
    r.render(data["template"].as_str().ok_or("missing template")?, 0)?;
    Ok(r.out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fields_are_not_code() {
        let d = json!({"template":"[[$a]]", "chunks":{"a":"[[*title]]"},
            "fields":{"title":"<x> [[$a]]"}});
        assert_eq!(run(&d).unwrap(), "&lt;x&gt; [[$a]]");
    }

    #[test]
    fn cycles_are_bounded() {
        assert!(run(&json!({"template":"[[$a]]","chunks":{"a":"[[$a]]"}})).is_err());
    }
}
