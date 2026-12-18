//! Local format 2: complete, self-contained files. .terra is never authoritative.
use super::{project::*, *};
use std::path::Path;
pub(super) const POLICIES: [&str; 3] = ["inventory.json", "accounts.json", "runtime.json"];
pub(super) fn baseline(site: V, policies: &Files) -> Result<Files> {
    let mut files = split(site)?;
    for (name, body) in policies {
        ensure!(POLICIES.contains(&name.as_str()), "Unknown project policy");
        files.insert(name.clone(), body.clone());
    }
    Ok(files)
}
fn split(mut site: V) -> Result<Files> {
    let pages = site["pages"].as_array().context("Pages")?;
    let ids: BTreeMap<_, _> = pages
        .iter()
        .map(|p| (p["id"].as_u64().unwrap_or_default(), p))
        .collect();
    let mut names = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    for p in pages {
        let id = p["id"].as_u64().context("ID")?;
        let mut parts = vec![];
        let mut current = p;
        while current["id"] != 1 {
            ensure!(parts.len() < 32, "Deep page tree");
            let slug = string(current, "slug")?;
            ensure!(
                !slug.is_empty() && !slug.starts_with('.') && !slug.contains(['/', '\\', ':']),
                "Unsafe slug"
            );
            parts.push(slug);
            current = ids
                .get(&current["parent"].as_u64().context("Parent")?)
                .context("Missing parent")?;
        }
        parts.reverse();
        let mut key = if parts.is_empty() {
            "pages/index.md".into()
        } else {
            format!("pages/{}.md", parts.join("/"))
        };
        if id != 1 && (key == "pages/index.md" || !used.insert(key.clone())) {
            key = format!("pages/doc-{id}.md")
        }
        names.insert(format!("pages/{id}.md"), key);
    }
    let mut out = Files::new();
    if let Some(dict) = site.as_object_mut().unwrap().remove("dictionaries") {
        for (k, v) in dict.as_object().context("Dictionaries")? {
            out.insert(filename("locales", k, "json")?, dump(v));
        }
    }
    for (k, v) in render(&site)? {
        let name = names.remove(&k).unwrap_or(k);
        ensure!(out.insert(name, v).is_none(), "Duplicate file name")
    }
    Ok(out)
}
pub(super) fn walk(root: &Path, rel: &str, depth: usize, files: &mut Files) -> Result<()> {
    ensure!(depth <= 34, "Nested files exceed limit");
    let folder = root.join(rel);
    ensure!(!folder.is_symlink(), "Unsafe directory");
    if !folder.try_exists()? {
        return Ok(());
    }
    for item in std::fs::read_dir(folder)? {
        let path = item?.path();
        let leaf = path.file_name().unwrap().to_str().context("UTF-8")?;
        ensure!(!path.is_symlink(), "Link in sources");
        if leaf.starts_with('.') {
            continue;
        }
        let key = format!("{rel}/{leaf}");
        if path.is_dir() {
            walk(root, &key, depth + 1, files)?;
            continue;
        }
        if (rel.starts_with("pages") && leaf.ends_with(".md"))
            || (rel.starts_with("components")
                && matches!(
                    leaf,
                    "template.html" | "component.json" | "style.css" | "script.js"
                ))
        {
            files.insert(key, scan::read(&path)?);
        }
    }
    Ok(())
}
pub(super) fn assemble(files: &Files, descriptor: &V) -> Result<V> {
    let mut site: V = serde_json::from_str(files.get("site.json").context("Missing site.json")?)?;
    ensure!(
        site.is_object() && site.get("pages").is_none(),
        "Invalid site config"
    );
    site["version"] = json!(1);
    site["templates"] = json!({});
    site["chunks"] = json!({});
    let mut ids = BTreeMap::new();
    let mut components = BTreeMap::<String, V>::new();
    for (path, raw) in files {
        if path == "site.json" {
            continue;
        }
        if path == "runtime.json" {
            serde_json::from_str::<crate::sealed::Features>(raw)?.validate()?;
            continue;
        }
        if path == "inventory.json" {
            serde_json::from_str::<crate::sealed::Inventory>(raw)?.validate()?;
            continue;
        }
        if path == "accounts.json" {
            ensure!(
                serde_json::from_str::<V>(raw)? == json!({"registration":"invite"}),
                "Only explicit invitation registration is supported"
            );
            continue;
        }
        let (kind, name) = path.split_once('/').context("Source path")?;
        if kind == "pages" {
            let page = plans::parse(raw)?;
            let id = page["id"]
                .as_u64()
                .context("Set a stable numeric id for each local page")?;
            ensure!(
                id > 0 && ids.insert(id, page).is_none(),
                "Duplicate or invalid page id {id}"
            );
            continue;
        }
        if kind == "components" {
            let (k, file) = name.split_once('/').context("Component subdirectory")?;
            ensure!(
                k.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                    && !file.contains('/'),
                "Invalid component folder"
            );
            components.entry(k.into()).or_insert(json!({}))[file] = json!(raw);
            continue;
        }
        let (stem, ext) = name.rsplit_once('.').context("Extension")?;
        let key = reqwest::Url::parse(&format!("https://localhost/?key={stem}"))?
            .query_pairs()
            .next()
            .context("Key")?
            .1
            .into_owned();
        ensure!(
            (TYPES.contains(&(kind, ext)) || kind == "locales" && ext == "json")
                && filename(kind, &key, ext)? == *path,
            "Noncanonical file name"
        );
        let map = if kind == "locales" {
            "dictionaries"
        } else {
            kind
        };
        ensure!(
            site[map].is_null() || site[map].is_object(),
            "Invalid collection"
        );
        site[map][key] = if ext == "json" {
            serde_json::from_str(raw)?
        } else {
            json!(raw)
        };
    }
    for (k, component) in components {
        ensure!(site["chunks"].get(&k).is_none(), "Duplicate component {k}");
        let meta: V = serde_json::from_str(string(&component, "component.json")?)?;
        ensure!(meta["name"] == k, "Component name mismatch");
        let mut html = string(&component, "template.html")?.to_owned();
        if component.get("style.css").is_some() {
            html =
                format!("<link rel=\"stylesheet\" href=\"/assets/components/{k}/style.css\">{html}")
        }
        if component.get("script.js").is_some() {
            html.push_str(&format!(
                "<script defer src=\"/assets/components/{k}/script.js\"></script>"
            ))
        }
        site["chunks"][k] = json!(html);
    }
    let mut ordered = vec![];
    for id in descriptor["order"].as_array().context("Page order")? {
        if let Some(page) = ids.remove(&id.as_u64().context("Invalid ID")?) {
            ordered.push(page)
        }
    }
    ordered.extend(ids.into_values());
    site["pages"] = V::Array(ordered);
    Ok(site)
}
