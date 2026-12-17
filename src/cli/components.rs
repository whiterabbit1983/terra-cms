use super::*;
use std::path::Path;
const PARTS: [(&str, &str); 5] = [
    (
        "Hero",
        r#"<header class="hero"><h1>[[*title]]</h1><p>[[*description]]</p></header>"#,
    ),
    ("Navigation", r#"<nav aria-label="Menu">[[Menu]]</nav>"#),
    (
        "Footer",
        r#"<footer><a href="/">[[++site_name]]</a></footer>"#,
    ),
    (
        "Article",
        r#"<article><h1>[[*title]]</h1>[[*content]]</article>"#,
    ),
    (
        "Layout",
        r#"<style>body{margin:auto;padding:2rem;max-width:70rem;font:1.15rem/1.6 system-ui;color:#162338;background:#f7fafb}a{color:#16578c}nav,footer{padding:1rem 0}main{padding:2rem 0}img{max-width:100%;height:auto}.hero{padding:2rem;background:#d9edf5;border-radius:1rem}</style>"#,
    ),
];
pub(super) fn write(a: &V) -> Result<V> {
    let key = string(a, "name")?;
    let body = PARTS
        .iter()
        .find(|row| row.0 == key)
        .context("Unknown component")?
        .1;
    let root = Path::new(string(a, "directory")?);
    scan::scan(root)?;
    let dir = root.join("chunks");
    project::mkdir(&dir)?;
    let path = dir.join(format!("{key}.html"));
    project::write(&path, body)?;
    Ok(json!({"path":path,"include":format!("[[${key}]]")}))
}
pub(super) fn list() -> V {
    json!(PARTS.map(|v| v.0))
}
pub(super) fn site(kind: &str, lang: &str, title: &str) -> V {
    let rows = match kind {
        "business" => vec![
            ("services", "Services", "Услуги"),
            ("about", "About", "О компании"),
            ("contact", "Contact", "Контакты"),
        ],
        "blog" => vec![
            ("news", "News", "Новости"),
            ("article", "First article", "Первая статья"),
        ],
        "catalog" => vec![
            ("products", "Products", "Каталог"),
            ("orders", "Orders", "Заказы"),
        ],
        _ => vec![
            ("work", "Portfolio", "Портфолио"),
            ("contact", "Contact", "Контакты"),
        ],
    };
    let mut pages = vec![
        json!({"id":1,"parent":0,"slug":"","title":title,"content":title,"template":"Base","fields":{},"published":true,"menu":true}),
    ];
    for (i, (slug, en, ru)) in rows.into_iter().enumerate() {
        let label = if lang == "ru" { ru } else { en };
        pages.push(json!({"id":i+2,"parent":1,"slug":slug,"title":label,"content":label,"template":"Base","fields":{},"menu":true,"published":true}))
    }
    let chunks: BTreeMap<_, _> = PARTS.into_iter().collect();
    json!({"version":1,"pages":pages,"chunks":chunks,"settings":{"site_name":title},"templates":{"Base":format!("<!doctype html><html lang=\"{lang}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">[[Seo]][[$Layout]][[$Navigation]]<main>[[$Article]]</main>[[$Footer]]</html>")}})
}
