use crate::{
    packages,
    tags::{self, Params},
};
use serde_json::Value;

pub fn escape(s: &str) -> String {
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

type Groups = std::collections::BTreeMap<String, Vec<Params>>;
struct Renderer<'a> {
    groups: &'a Groups,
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

    fn filtered(&mut self, value: &str, filters: &[&str]) -> Result<(), &'static str> {
        self.push(&escape(&tags::filter(value.to_string(), filters)?))
    }

    fn render(&mut self, mut src: &str, depth: usize, params: &Params) -> Result<(), &'static str> {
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
            let (name, filters, args) = tags::parse(tag.trim());
            match name {
                "*content" if filters.is_empty() => self.push(d["html"].as_str().unwrap_or(""))?,
                "*content" => self.filtered(d["html"].as_str().unwrap_or(""), &filters)?,
                "Rows" if args.contains_key("field") && args.contains_key("tpl") => {
                    if let (Some(rows), Some(chunk)) = (
                        self.groups.get(&args["field"]),
                        d["chunks"][&args["tpl"]].as_str(),
                    ) {
                        for row in rows {
                            self.budget = self.budget.checked_sub(1).ok_or("tag limit")?;
                            self.render(chunk, depth + 1, row)?;
                        }
                    }
                }
                "Account" => self.push(r#"<a href="/account">Личный кабинет</a>"#)?,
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
                        self.render(chunk, depth + 1, &args)?;
                    }
                }
                t if t.starts_with("++") => {
                    self.filtered(d["settings"][&t[2..]].as_str().unwrap_or(""), &filters)?
                }
                t if t.starts_with('+') => self.filtered(
                    params.get(&t[1..]).map(String::as_str).unwrap_or(""),
                    &filters,
                )?,
                t if t.starts_with('~') => {
                    self.filtered(d["links"][&t[1..]].as_str().unwrap_or(""), &filters)?
                }
                t if t.starts_with('@') => {
                    self.calls = self.calls.checked_sub(1).ok_or("Extension limit")?;
                    let payload = serde_json::json!({"fields":d["fields"],"args":args}).to_string();
                    let value = packages::snippet(&t[1..], &payload)?;
                    self.filtered(&value, &filters)?;
                }
                t if d["snippets"][t].is_string() => {
                    self.calls = self.calls.checked_sub(1).ok_or("Лимит вызовов сниппетов")?;
                    let value = script(d["snippets"][t].as_str().unwrap(), d, String::new())?;
                    self.filtered(&value, &filters)?;
                }
                t if t.starts_with('*') => {
                    self.filtered(d["fields"][&t[1..]].as_str().unwrap_or(""), &filters)?;
                }
                _ => self.push(&format!("[[{tag}]]"))?,
            }
            src = tail;
        }
        self.push(src)
    }
}

#[cfg(test)]
fn run(data: &Value) -> Result<String, &'static str> {
    with_rows(&Groups::new(), data)
}

pub fn with_rows(groups: &Groups, data: &Value) -> Result<String, &'static str> {
    let mut r = Renderer {
        groups,
        data,
        out: String::new(),
        budget: 4096,
        calls: 32,
    };
    let template = packages::emit(
        "template",
        data["template"].as_str().ok_or("missing template")?.into(),
    )?;
    r.render(&template, 0, &Params::new())?;
    if let Some(plugins) = data["plugins"].as_object() {
        for code in plugins.values() {
            r.out = script(code.as_str().unwrap(), data, r.out)?;
        }
    }
    packages::emit("render", r.out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rows_escape_values_and_bound_recursion() {
        let groups: Groups =
            serde_json::from_value(json!({"cards":[{"text":"<a> [[Menu]]"},{"text":"B"}]}))
                .unwrap();
        let mut d = json!({"template":"[[Rows? &field=`cards` &tpl=`Card`]]","chunks":{"Card":"[[+text]];"}});
        assert_eq!(with_rows(&groups, &d).unwrap(), "&lt;a&gt; [[Menu]];B;");
        d["chunks"]["Card"] = d["template"].clone();
        assert!(with_rows(&groups, &d).is_err());
    }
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
    fn modifiers_and_parameters() {
        let d = json!({"template":"[[$Card? &label=`ab:c`]] [[*missing:default=`<none>`]] [[*x:eq=`a`:then=`yes`:else=`no`]]",
            "chunks":{"Card":"[[+label:upper:limit=`3`]]"},"fields":{"x":"a"}});
        assert_eq!(run(&d).unwrap(), "AB: &lt;none&gt; yes");
    }

    #[test]
    fn cycles_are_bounded() {
        assert!(run(&json!({"template":"[[$a]]","chunks":{"a":"[[$a]]"}})).is_err());
    }
}
