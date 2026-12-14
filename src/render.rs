use serde_json::Value;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn engine() -> rhai::Engine {
    let mut e = rhai::Engine::new();
    e.set_max_operations(12000)
        .set_max_call_levels(12)
        .set_max_string_size(2_000_000)
        .set_max_array_size(256)
        .set_max_map_size(128)
        .set_max_variables(64)
        .set_max_expr_depths(32, 16)
        .disable_symbol("eval")
        .disable_symbol("print")
        .disable_symbol("debug");
    e
}

pub fn check(source: &str) -> Result<(), &'static str> {
    if source.len() > 16384 {
        return Err("Слишком большой скрипт");
    }
    engine()
        .compile(source)
        .map(|_| ())
        .map_err(|_| "Ошибка синтаксиса Rhai")
}

fn script(code: &str, data: &Value, body: String) -> Result<String, &'static str> {
    let mut scope = rhai::Scope::new();
    for name in ["title", "url", "lang", "id"] {
        scope.push_constant(
            name,
            data["fields"][name].as_str().unwrap_or("").to_string(),
        );
    }
    scope.push("html", body);
    engine()
        .eval_with_scope::<String>(&mut scope, code)
        .map_err(|_| "Ошибка Rhai: проверьте тип результата и лимиты")
}

struct Renderer<'a> {
    data: &'a Value,
    out: String,
    budget: usize,
    calls: usize,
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
                name @ ("Menu" | "Languages") => {
                    let list = if name == "Menu" { "menu" } else { "languages" };
                    if let Some(items) = d[list].as_array() {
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
                t if t.starts_with("++") => {
                    self.push(&escape(d["settings"][&t[2..]].as_str().unwrap_or("")))?
                }
                t if t.starts_with('~') => self.push(d["links"][&t[1..]].as_str().unwrap_or(""))?,
                t if d["snippets"][t].is_string() => {
                    self.calls = self.calls.checked_sub(1).ok_or("Лимит вызовов сниппетов")?;
                    let value = script(d["snippets"][t].as_str().unwrap(), d, String::new())?;
                    self.push(&escape(&value))?;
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
        calls: 32,
    };
    r.render(data["template"].as_str().ok_or("missing template")?, 0)?;
    if let Some(plugins) = data["plugins"].as_object() {
        for code in plugins.values() {
            r.out = script(code.as_str().unwrap(), data, r.out)?;
        }
    }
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
    fn extensions() {
        let d = json!({"template":"[[Greeting]] [[++site]] [[~3]]","fields":{"title":"<x>"},
            "snippets":{"Greeting":"title + \"!\""},"settings":{"site":"Terra"},"links":{"3":"/news"},
            "plugins":{"Footer":"html + \".\""}});
        assert_eq!(run(&d).unwrap(), "&lt;x&gt;! Terra /news.");
        assert!(script("loop {}", &d, String::new()).is_err());
    }

    #[test]
    fn cycles_are_bounded() {
        assert!(run(&json!({"template":"[[$a]]","chunks":{"a":"[[$a]]"}})).is_err());
    }
}
