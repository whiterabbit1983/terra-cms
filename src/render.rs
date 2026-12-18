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

pub(crate) mod fragments;
type Groups = std::collections::BTreeMap<String, Vec<Params>>;
struct Renderer<'a> {
    listing: Option<crate::site::lists::Listing<'a>>,
    groups: &'a Groups,
    data: &'a Value,
    links: &'a Value,
    out: String,
    budget: usize,
    cacheable: bool,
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

    fn arguments(
        &mut self,
        args: &mut Params,
        params: &Params,
        only: Option<&str>,
    ) -> Result<(), &'static str> {
        let mut bytes = 0;
        for (key, arg) in args {
            if only.is_some_and(|k| k != key) || !arg.contains("[[") {
                continue;
            }
            let mut rest = arg.as_str();
            let mut output = String::new();
            while let Some((plain, nested)) = rest.split_once("[[") {
                self.budget = self.budget.checked_sub(1).ok_or("tag limit")?;
                let (tag, tail) = tags::take(nested).ok_or("Unclosed argument tag")?;
                let (name, filters, inner) = tags::parse(tag);
                if !inner.is_empty() || tag.contains("[[") {
                    return Err("Expected scalar argument");
                }
                if tag.trim_start().starts_with('!') {
                    self.cacheable = false
                }
                let value = if let Some(field) = name.strip_prefix('*') {
                    self.data["fields"][field].as_str()
                } else if let Some(key) = name.strip_prefix('%') {
                    self.data["dictionary"][key].as_str()
                } else if let Some(setting) = name.strip_prefix("++") {
                    self.data["settings"][setting].as_str()
                } else if let Some(param) = name.strip_prefix('+') {
                    params.get(param).map(String::as_str)
                } else if let Some(id) = name.strip_prefix('~') {
                    self.links[id].as_str()
                } else {
                    return Err("Expected scalar argument");
                };
                let value = tags::filter(value.unwrap_or_default().into(), &filters)?;
                bytes += plain.len() + value.len();
                if bytes > 1_000_000 {
                    return Err("Argument output limit");
                }
                output.push_str(plain);
                output.push_str(&value);
                rest = tail;
            }
            output.push_str(rest);
            *arg = output;
        }
        Ok(())
    }

    fn render_blocks(&mut self, rows: &[Params], depth: usize) -> Result<(), &'static str> {
        let d = self.data;
        for row in rows {
            self.budget = self.budget.checked_sub(1).ok_or("tag limit")?;
            let tag = match row["type"].as_str() {
                "@section" | "@container" => {
                    let tag = if row["type"] == "@section" {
                        "section"
                    } else {
                        "div"
                    };
                    let children: Vec<Params> =
                        serde_json::from_str(&row["children"]).map_err(|_| "Проверьте секцию")?;
                    let css =
                        crate::site::rows::group_style(row).ok_or("Недопустимый стиль секции")?;
                    let style = if css.is_empty() {
                        String::new()
                    } else {
                        format!(" style=\"{css}\"")
                    };
                    let mut classes = String::new();
                    for device in ["phone", "tablet", "desktop"] {
                        if row.contains_key(device) {
                            classes.push_str(" terra-hide-");
                            classes.push_str(device);
                        }
                    }
                    if !classes.is_empty() {
                        self.push("<style>@media(width < 600px){.terra-hide-phone{display:none!important}}@media(600px <= width < 1000px){.terra-hide-tablet{display:none!important}}@media(width >= 1000px){.terra-hide-desktop{display:none!important}}</style>")?;
                    }
                    self.push(&format!("<{tag} class=\"terra-group{classes}\"{style}>"))?;
                    self.render_blocks(&children, depth + 1)?;
                    self.push(&format!("</{tag}>"))?;
                    continue;
                }
                "columns" => {
                    self.push(r#"<div class="terra-columns" style="display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,16rem),1fr));gap:1rem">"#)?;
                    for key in ["left", "right", "third"] {
                        if let Some(value) = row.get(key) {
                            let children: Vec<Params> =
                                serde_json::from_str(value).map_err(|_| "Проверьте колонки.")?;
                            self.push("<div>")?;
                            self.render_blocks(&children, depth + 1)?;
                            self.push("</div>")?;
                        }
                    }
                    self.push("</div>")?;
                    continue;
                }
                "heading" => "h2",
                "paragraph" => "p",
                "quote" => "blockquote",
                "image" => {
                    let photo = escape(&row["photo"]);
                    let img = format!(
                        r#"<img loading="lazy" src="{}" alt="{}">"#,
                        photo,
                        escape(&row["alt"])
                    );
                    if let Some(widths) = row.get("widths") {
                        let srcset = widths
                            .split(',')
                            .map(|w| format!("{photo}/webp/{w} {w}w"))
                            .collect::<Vec<_>>()
                            .join(", ");
                        self.push(&format!(r#"<figure><picture><source type="image/webp" srcset="{}" sizes="100vw">{img}</picture></figure>"#,escape(&srcset)))?;
                    } else {
                        self.push(&format!("<figure>{img}</figure>"))?;
                    }
                    continue;
                }
                name => {
                    let chunk = d["chunks"][name].as_str().ok_or("Нет чанка секции.")?;
                    self.render(chunk, depth + 1, row)?;
                    continue;
                }
            };
            self.push(&format!(
                "<{tag}>{}</{tag}>",
                escape(&row["text"]).replace('\n', "<br>")
            ))?
        }
        Ok(())
    }
    fn render(&mut self, mut src: &str, depth: usize, params: &Params) -> Result<(), &'static str> {
        if depth > 12 {
            return Err("chunk nesting limit");
        }
        if depth > 0 {
            src = tags::typed_body(src, params)?;
        }
        let d = self.data;
        while let Some((before, rest)) = src.split_once("[[") {
            self.push(before)?;
            let Some((tag, tail)) = tags::take(rest) else {
                self.push("[[")?;
                return self.push(rest);
            };
            self.budget = self.budget.checked_sub(1).ok_or("tag limit")?;
            if tag.trim_start().starts_with('!') {
                self.cacheable = false
            }
            let (name, filters, mut args) = tags::parse(tag.trim());
            if name.starts_with('$') || matches!(name, "Resources" | "Catalog") {
                for f in &filters {
                    if let Some(key) = f.trim().strip_prefix("use=") {
                        let source = d["chunks"][key.trim_matches('`')]
                            .as_str()
                            .ok_or("Missing property set")?;
                        tags::properties(source, &mut args)?;
                    }
                }
            }
            if name.starts_with(['$', '@']) {
                self.arguments(&mut args, params, None)?
            }
            match name {
                "Cache" if args.contains_key("chunk") => {
                    self.fragment(&args["chunk"], depth, tag.trim_start().starts_with('!'))?
                }
                "Slot" if args.contains_key("name") => {
                    if let Some(key) = d["slots"][&args["name"]]
                        .as_str()
                        .or_else(|| args.get("fallback").map(String::as_str))
                    {
                        let source = d["chunks"][key].as_str().ok_or("Unknown slot chunk")?;
                        self.render(source, depth + 1, params)?
                    }
                }
                "Gallery" | "Records" | "Comments"
                    if self.listing.is_some_and(|l| l.query.development) =>
                {
                    self.push(&format!("<aside>{name} · Operator</aside>"))?;
                }
                "Gallery" if self.listing.is_some_and(|l| l.query.sealed) => {
                    self.push(r#"<section data-terra-gallery></section><script defer src="/assets/terra-gallery.js"></script>"#)?;
                }
                "Records" if self.listing.is_some_and(|l| l.query.sealed) => {
                    let model = args.get("model").ok_or("Missing model")?;
                    if !crate::sealed::identifier(model) {
                        return Err("Invalid model name");
                    }
                    self.push(&format!(r#"<section data-terra-model="{model}"></section><script defer src="/assets/terra-records.js"></script>"#))?;
                }
                "Comments" => {
                    if !self.listing.is_some_and(|l| l.query.sealed) {
                        self.cacheable = false;
                    }
                    if let Some(l) = self.listing {
                        self.push(&l.query.comments)?
                    }
                }
                "Alternates" => self.push(d["alternates"].as_str().unwrap_or(""))?,
                "Seo" => self.push(d["seo"].as_str().unwrap_or(""))?,
                "*content" if filters.is_empty() => self.push(d["html"].as_str().unwrap_or(""))?,
                "*content" => self.filtered(d["html"].as_str().unwrap_or(""), &filters)?,
                "If" if args.contains_key("value") && args.contains_key("then") => {
                    self.arguments(&mut args, params, Some("value"))?;
                    self.arguments(&mut args, params, Some("value2"))?;
                    let yes = tags::condition(&args)?;
                    if let Some(chunk) = args
                        .get(if yes { "then" } else { "else" })
                        .and_then(|k| d["chunks"][k].as_str())
                    {
                        self.render(chunk, depth + 1, params)?
                    }
                }
                "Each" if args.contains_key("field") && args.contains_key("tpl") => {
                    if let (Some(values), Some(chunk)) = (
                        d["fields"][&args["field"]].as_str(),
                        d["chunks"][&args["tpl"]].as_str(),
                    ) {
                        for (i, value) in values.split('|').filter(|v| !v.is_empty()).enumerate() {
                            self.budget = self.budget.checked_sub(1).ok_or("tag limit")?;
                            let row = Params::from([
                                ("idx".into(), (i + 1).to_string()),
                                ("value".into(), value.into()),
                            ]);
                            self.render(chunk, depth + 1, &row)?
                        }
                    }
                }
                "Catalog" | "Resources" if args.contains_key("tpl") => {
                    self.calls = self.calls.checked_sub(1).ok_or("Query limit")?;
                    let chunk = d["chunks"][&args["tpl"]]
                        .as_str()
                        .ok_or("Нет чанка выборки.")?;
                    self.arguments(&mut args, params, Some("equals"))?;
                    if let Some(listing) = self.listing {
                        let filter = if name == "Catalog" {
                            Some(listing.catalog(&args)?)
                        } else {
                            None
                        };
                        let (rows, pager) =
                            listing.resources(&args, self.links, filter.as_ref())?;
                        if let Some(f) = filter {
                            self.push(&f.form)?;
                            if rows.is_empty() {
                                self.push("<p>Нет подходящих страниц</p>")?
                            }
                        }
                        for row in rows {
                            self.budget = self.budget.checked_sub(1).ok_or("tag limit")?;
                            if row.get("group_first").is_some_and(|s| s == "1")
                                && let Some(key) = args.get("groupTpl")
                            {
                                self.render(
                                    d["chunks"][key].as_str().ok_or("Missing group header")?,
                                    depth + 1,
                                    &row,
                                )?;
                            }
                            self.render(chunk, depth + 1, &row)?;
                        }
                        self.push(&pager)?;
                    }
                }
                "Form" if args.contains_key("name") => {
                    if let Some(listing) = self.listing
                        && let Some(form) = listing.site.webforms.get(&args["name"])
                    {
                        if listing.query.sealed {
                            if args.get("async").is_some_and(|v| v == "1") {
                                return Err("Async forms require a live writer");
                            }
                            self.push(&form.sealed_html(&args["name"]))?;
                            src = tail;
                            continue;
                        }
                        self.cacheable = false;
                        self.push(&form.html(
                            &args["name"],
                            &listing.query.csrf,
                            args.get("async").is_some_and(|v| v == "1"),
                        ))?;
                    }
                }
                "Search" => {
                    self.calls = self.calls.checked_sub(1).ok_or("Query limit")?;
                    let listing = self.listing.ok_or("Нет контекста поиска.")?;
                    let q = listing.query.q.trim();
                    self.push(&format!(r#"<form method="get" role="search"><input type="search" name="q" maxlength="128" value="{}" aria-label="Поиск"><button>Искать</button></form>"#,escape(q)))?;
                    if !q.is_empty() {
                        let rows = listing.search(&args, self.links)?;
                        if rows.is_empty() {
                            self.push("<p>Ничего не найдено</p>")?
                        }
                        for row in rows {
                            if let Some(key) = args.get("tpl") {
                                self.render(
                                    d["chunks"][key].as_str().ok_or("Нет чанка результата.")?,
                                    depth + 1,
                                    &row,
                                )?
                            } else {
                                self.push(&format!(
                                    r#"<article><a href="{}">{}</a><p>{}</p></article>"#,
                                    escape(&row["url"]),
                                    escape(&row["title"]),
                                    escape(&row["excerpt"])
                                ))?;
                            }
                        }
                    }
                }
                "Breadcrumbs" => {
                    if let Some(listing) = self.listing {
                        self.push(r#"<nav aria-label="Путь">"#)?;
                        for (i, row) in listing.trail(self.links).into_iter().enumerate() {
                            if i > 0 {
                                self.push(" / ")?
                            }
                            if let Some(key) = args.get("tpl") {
                                self.render(
                                    d["chunks"][key].as_str().ok_or("Нет чанка пути.")?,
                                    depth + 1,
                                    &row,
                                )?
                            } else if row["active"] == "1" {
                                self.push(&escape(&row["title"]))?
                            } else {
                                self.push(&format!(
                                    r#"<a href="{}">{}</a>"#,
                                    escape(&row["url"]),
                                    escape(&row["title"])
                                ))?
                            }
                        }
                        self.push("</nav>")?
                    }
                }
                "Blocks" if args.contains_key("field") => {
                    let key = &args["field"];
                    if let Some(rows) = self.groups.get(key)
                        && self.listing.is_some_and(|l| l.blocks(key))
                    {
                        self.render_blocks(rows, depth)?;
                    }
                }
                "Rows" if args.contains_key("field") && args.contains_key("tpl") => {
                    if let (Some(rows), Some(chunk)) = (
                        self.groups.get(&args["field"]),
                        d["chunks"][&args["tpl"]].as_str(),
                    ) {
                        let mut selected: Vec<_> = rows
                            .iter()
                            .filter(|row| {
                                args.get("where").is_none_or(|key| {
                                    row.get(key).is_some_and(|v| Some(v) == args.get("equals"))
                                })
                            })
                            .collect();
                        if let Some(key) = args.get("sort") {
                            selected.sort_by(|a, b| {
                                let order = if args.get("numeric").is_some_and(|v| v == "1") {
                                    let number = |r: &Params| {
                                        r.get(key)
                                            .and_then(|v| v.parse::<f64>().ok())
                                            .unwrap_or_default()
                                    };
                                    number(a).total_cmp(&number(b))
                                } else {
                                    a.get(key).cmp(&b.get(key))
                                };
                                if args.get("order").is_some_and(|v| v == "desc") {
                                    order.reverse()
                                } else {
                                    order
                                }
                            })
                        }
                        let count = |name: &str, default: usize| {
                            args.get(name)
                                .map(|v| v.parse::<usize>())
                                .transpose()
                                .map(|n| n.unwrap_or(default))
                                .map_err(|_| "Проверьте диапазон строк.")
                        };
                        for row in selected
                            .into_iter()
                            .skip(count("offset", 0)?)
                            .take(count("limit", 100)?)
                        {
                            self.budget = self.budget.checked_sub(1).ok_or("tag limit")?;
                            self.render(chunk, depth + 1, row)?;
                        }
                    }
                }
                "Account" => self.push(r#"<a href="/account">Личный кабинет</a>"#)?,
                "Menu" if !args.is_empty() => {
                    self.calls = self.calls.checked_sub(1).ok_or("Query limit")?;
                    let listing = self.listing.ok_or("Нет контекста меню.")?;
                    let mut previous = 0;
                    for (level, row) in listing.navigation(&args, self.links)? {
                        self.budget = self.budget.checked_sub(1).ok_or("tag limit")?;
                        if level > previous {
                            self.push("<ul>")?
                        } else {
                            self.push("</li>")?;
                            for _ in level..previous {
                                self.push("</ul></li>")?
                            }
                        }
                        previous = level;
                        self.push("<li>")?;
                        let active = row["active"] == "1";
                        if let Some(key) = args.get(if active && args.contains_key("activeTpl") {
                            "activeTpl"
                        } else {
                            "tpl"
                        }) {
                            let chunk = d["chunks"][key].as_str().ok_or("Нет чанка меню.")?;
                            self.render(chunk, depth + 1, &row)?
                        } else {
                            self.push(&format!(
                                r#"<a href="{}"{}>{}</a>"#,
                                escape(&row["url"]),
                                if active {
                                    r#" aria-current="page""#
                                } else {
                                    ""
                                },
                                escape(&row["title"])
                            ))?
                        }
                    }
                    for _ in 0..previous {
                        self.push("</li></ul>")?
                    }
                }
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
                t if t.starts_with('%') => {
                    self.arguments(&mut args, params, None)?;
                    let mut rest = d["dictionary"][&t[1..]].as_str().unwrap_or_default();
                    let mut value = String::new();
                    while let Some((prefix, tail)) = rest.split_once('{') {
                        value.push_str(prefix);
                        let Some((key, end)) = tail.split_once('}') else {
                            value.push('{');
                            rest = tail;
                            break;
                        };
                        if let Some(v) = args.get(key) {
                            value.push_str(v)
                        } else {
                            value.push('{');
                            value.push_str(key);
                            value.push('}')
                        }
                        if value.len() > 1_000_000 {
                            return Err("Translation output limit");
                        }
                        rest = end
                    }
                    value.push_str(rest);
                    self.filtered(&value, &filters)?
                }
                t if t.starts_with("++") => {
                    self.filtered(d["settings"][&t[2..]].as_str().unwrap_or(""), &filters)?
                }
                t if t.starts_with('+') => self.filtered(
                    params.get(&t[1..]).map(String::as_str).unwrap_or(""),
                    &filters,
                )?,
                t if t.starts_with('~') => {
                    self.filtered(self.links[&t[1..]].as_str().unwrap_or(""), &filters)?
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
    with_rows(&Groups::new(), data).map(|r| r.0)
}

#[cfg(test)]
fn with_rows(groups: &Groups, data: &Value) -> Result<(String, bool), &'static str> {
    with_context(groups, data, &data["links"], None)
}
pub(crate) fn with_context(
    groups: &Groups,
    data: &Value,
    links: &Value,
    listing: Option<crate::site::lists::Listing<'_>>,
) -> Result<(String, bool), &'static str> {
    let mut r = Renderer {
        listing,
        groups,
        data,
        links,
        out: String::new(),
        budget: 4096,
        cacheable: true,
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
    Ok((packages::emit("render", r.out)?, r.cacheable))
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
        assert_eq!(with_rows(&groups, &d).unwrap().0, "&lt;a&gt; [[Menu]];B;");
        d["chunks"]["Card"] = d["template"].clone();
        assert!(with_rows(&groups, &d).is_err());
    }
    #[test]
    fn arguments_stay_data() {
        let d = json!({"template":"[[$Card? &label=`Go [[*title:default=`A&B`]] & [[++site]]` &path=`[[~2]]`]]",
            "fields":{"title":"<x> [[Menu]] &foo=bar"},"settings":{"site":"News"},"links":{"2":"/about"},
            "chunks":{"Card":"[[+label]]:[[!+path]]"}});
        let (body, cacheable) = with_rows(&Groups::new(), &d).unwrap();
        assert_eq!(body, "Go &lt;x&gt; [[Menu]] &amp;foo=bar &amp; News:/about");
        assert!(!cacheable);
    }
    #[test]
    fn compound_condition() {
        let mut d = json!({"template":"[[If? &value=`[[*price]]` &op=`gte` &is=`9` &logic=`and` &value2=`[[*city]]` &op2=`in` &is2=`A|B` &then=`Yes` &else=`No`]]","fields":{"price":"10","city":"B"},"chunks":{"Yes":"Y","No":"N"}});
        assert_eq!(run(&d).unwrap(), "Y");
        d["fields"]["city"] = json!("C");
        assert_eq!(run(&d).unwrap(), "N");
        d["fields"]["price"] = json!("NaN");
        assert!(run(&d).is_err());
    }
    #[test]
    fn conditional_loop() {
        let d = json!({"template":"[[Each? &field=`topics` &tpl=`Item`]]","fields":{"topics":"A|B"},"chunks":{
            "Item":"[[If? &value=`[[+value]]` &is=`A` &then=`First` &else=`Other`]]",
            "First":"[[+idx]]:A;","Other":"[[+idx]]:other;"}});
        assert_eq!(run(&d).unwrap(), "1:A;2:other;");
    }
    #[test]
    fn translations_are_data() {
        let d = json!({"template":"[[%hi? &name=`[[*title]]`]] [[$C? &label=`[[%word]]`]]","dictionary":{"hi":"Hello {name}","word":"<ok>"},"fields":{"title":"[[Menu]] & {name}"},"chunks":{"C":"[[+label]]"}});
        assert_eq!(run(&d).unwrap(), "Hello [[Menu]] &amp; {name} &lt;ok&gt;")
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
