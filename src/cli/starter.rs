use super::*;
use std::path::Path;
mod showcase;
pub(super) const NAMES: &[&str] = &[
    "blank",
    "demo",
    "studio",
    "club",
    "walks",
    "business",
    "blog",
    "catalog",
    "portfolio",
    "shop",
    "portal",
    "members",
];
pub(super) fn validated(raw: V) -> Result<crate::Site> {
    let mut site: crate::Site = serde_json::from_value(raw)?;
    site.validate().map_err(anyhow::Error::msg)?;
    site.prepare_routes();
    Ok(site)
}
pub(super) fn load(root: &Path) -> Result<crate::Site> {
    load_observed(root, |_| {})
}
pub(super) fn load_observed(
    root: &Path,
    observe: impl FnOnce(&project::Files),
) -> Result<crate::Site> {
    let (mut data, old, local, changes) = scan::scan(root)?;
    observe(&local);
    if data["project"]["format"] == 2 {
        return validated(source::assemble(&local, &data["project"])?);
    }
    let base = data["base"].take();
    let site = if changes.as_array().unwrap().is_empty() {
        base
    } else {
        plans::proposal(base, &old, &local, &changes)?
    };
    validated(site)
}
pub(super) async fn run(opts: &Options, n: &str, a: &V) -> Result<V> {
    let root = Path::new(string(a, "directory")?);
    if n == "validate" {
        let site = load(root)?;
        static_files::preview(root)?;
        build::members(root)?;
        return Ok(json!({"valid":true,"version":site.version,"pages":site.pages.len()}));
    }
    let clients = setup::select(a["agent"].as_str().unwrap_or(""))?;
    let lang = string(a, "language")?;
    ensure!(matches!(lang, "ru" | "en"), "Language ru or en");
    let title = a["title"].as_str().unwrap_or(if lang == "ru" {
        "Мой сайт"
    } else {
        "My website"
    });
    let mut policies = project::Files::new();
    let mut raw = match string(a, "starter")? {
        kind @ ("shop" | "portal" | "members") => {
            showcase::site(kind, lang, a["title"].as_str(), &mut policies)
        }
        kind @ ("business" | "blog" | "catalog" | "portfolio") => {
            components::site(kind, lang, title)
        }
        "blank" => {
            json!({"version":1,"chunks":{},"pages":[{"id":1,"parent":0,"title":title,"slug":"","fields":{},"template":"Base","content":title,"published":true,"menu":true}],"templates":{"Base":format!("<!doctype html><html lang=\"{lang}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">[[Seo]]<nav>[[Menu]]</nav><main>[[*content]]</main></html>")}})
        }
        "demo" => serde_json::from_str(include_str!("../../demo.json"))?,
        key => manual::run("examples.show", &json!({"name":key}))?,
    };
    if a["title"].is_string() {
        raw["pages"][0]["title"] = json!(title)
    }
    let site = validated(raw)?;
    let mut result = project::create(
        json!({"format":2,"local":true,"order":site.pages.iter().map(|p|p.id).collect::<Vec<_>>()}),
        root,
        serde_json::to_value(site)?,
        BTreeMap::new(),
        policies,
    )?;
    result["agent"] = brief::run(opts, "agent.init", a).await?;
    if !clients.is_empty() {
        result["integrations"] = setup::generate(root, &clients, false)?;
    }
    Ok(result)
}
