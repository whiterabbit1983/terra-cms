use super::*;
use std::{collections::BTreeSet, path::Path};
fn rows<'a>(d: &'a V, key: &str) -> impl Iterator<Item = &'a V> {
    d[key].as_array().into_iter().flatten()
}
fn num(v: &V) -> u64 {
    v.as_u64()
        .or_else(|| v.as_str()?.parse().ok())
        .unwrap_or_else(|| u64::from(v == true))
}
fn text<'a>(v: &'a V, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn clean(s: &str) -> String {
    s.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .trim_matches('-')
        .into()
}
fn names(data: &V, key: &str, field: &str, prefix: &str) -> BTreeMap<u64, String> {
    let mut used = BTreeSet::new();
    if prefix == "tv" {
        used.extend(["url", "content", "pagetitle", "title", "id", "lang"].map(String::from))
    }
    rows(data, key)
        .map(|r| {
            let id = num(&r["id"]);
            let mut name = clean(text(r, field));
            if name.is_empty() || used.contains(&name) {
                name = format!("{prefix}{id}")
            }
            while !used.insert(name.clone()) {
                name.push('_')
            }
            (id, name)
        })
        .collect()
}
pub(super) fn run(a: &V) -> Result<V> {
    let data = scan::load(Path::new(string(a, "file")?))?;
    let home = num(&a["home"]);
    let mut pages: Vec<_> = rows(&data, "site_content")
        .filter(|p| p["context_key"].as_str().unwrap_or("web") == a["context"])
        .collect();
    pages.sort_by_key(|p| (num(&p["menuindex"]), num(&p["id"])));
    let ids: BTreeSet<_> = pages.iter().map(|p| num(&p["id"])).collect();
    ensure!(
        ids.len() == pages.len() && ids.contains(&home) && !ids.contains(&0),
        "Unique IDs and home required"
    );
    let remap = |id| {
        if id == home {
            1
        } else if id == 1 {
            home
        } else {
            id
        }
    };
    let mut site = json!({"version":1,"pages":[],"templates":{},"chunks":{},"variables":{},"settings":{},"snippets":{},"plugins":{},"groups":{},"policies":{}});
    let mut templates = names(&data, "site_templates", "templatename", "Template");
    let chunks = names(&data, "site_htmlsnippets", "name", "Chunk");
    let tv = names(&data, "site_tmplvars", "name", "tv");
    let markup = |s: &str| {
        let mut out = s
            .replace("[[~1]]", "[[~_HOME_]]")
            .replace(&format!("[[~{home}]]"), "[[~1]]")
            .replace("[[~_HOME_]]", &format!("[[~{home}]]"));
        for (key, map, tag) in [
            ("site_htmlsnippets", &chunks, "$"),
            ("site_tmplvars", &tv, "*"),
        ] {
            for r in rows(&data, key) {
                out = out.replace(
                    &format!("[[{tag}{}]]", text(r, "name")),
                    &format!("[[{tag}{}]]", map[&num(&r["id"])]),
                )
            }
        }
        out
    };
    for r in rows(&data, "site_templates") {
        site["templates"][&templates[&num(&r["id"])]] = json!(markup(text(r, "content")))
    }
    for r in rows(&data, "site_htmlsnippets") {
        site["chunks"][&chunks[&num(&r["id"])]] = json!(markup(text(r, "snippet")))
    }
    let mut warnings = vec![
        "Review templates, fields, aliases and tags. Scripts, accounts and media are not migrated."
            .to_owned(),
    ];
    let mut inherit = BTreeSet::new();
    for r in rows(&data, "site_tmplvars") {
        let id = num(&r["id"]);
        let targets: Vec<_> = rows(&data, "site_tmplvar_templates")
            .filter(|v| num(&v["tmplvarid"]) == id)
            .collect();
        let target = if targets.len() == 1 {
            templates
                .get(&num(&targets[0]["templateid"]))
                .cloned()
                .unwrap_or_default()
        } else {
            if targets.len() > 1 {
                warnings.push(format!("TV {id}: expanded template scope"))
            }
            String::new()
        };
        let fallback = text(r, "default_text");
        let mut def = json!({"kind":if matches!(text(r,"type"),"textarea"|"richtext"){"textarea"}else{"text"},"options":[],"template":target,"fallback":fallback});
        if fallback.trim().eq_ignore_ascii_case("@inherit") {
            inherit.insert(id);
            def["binding"] = json!("inherit");
            def["fallback"] = json!("")
        }
        site["variables"][&tv[&id]] = def;
    }
    let mut values = BTreeMap::new();
    for r in rows(&data, "site_tmplvar_contentvalues") {
        let k = num(&r["tmplvarid"]);
        if let Some(name) = tv.get(&k) {
            let v = text(r, "value");
            if inherit.contains(&k) && v.trim().eq_ignore_ascii_case("@inherit") {
                continue;
            }
            values.entry(num(&r["contentid"])).or_insert(json!({}))[name] = json!(v)
        }
    }
    let mut used = BTreeSet::new();
    for p in pages {
        let id = num(&p["id"]);
        let mut parent = num(&p["parent"]);
        if id == home {
            parent = 0
        } else if !ids.contains(&parent) {
            parent = home
        }
        let mut slug = clean(text(p, "alias"));
        if id == home {
            slug.clear()
        } else {
            if slug.is_empty() {
                slug = format!("page-{id}")
            }
            while (parent == home
                && matches!(slug.as_str(), "admin" | "account" | "media" | "files"))
                || !used.insert((parent, slug.clone()))
            {
                slug.push_str(&format!("-{id}"))
            }
        }
        let mut fields = values.remove(&id).unwrap_or(json!({}));
        for k in ["description", "longtitle", "introtext", "menutitle"] {
            if !text(p, k).is_empty() && fields.get(k).is_none() {
                fields[k] = p[k].clone()
            }
        }
        let template = templates.entry(num(&p["template"])).or_insert_with(|| {
            let mut name = "Imported".to_string();
            while site["templates"].get(&name).is_some() {
                name.push('_')
            }
            site["templates"][&name] = json!("[[*content]]");
            name
        });
        let class = text(p, "class_key")
            .rsplit('\\')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let content = text(p, "content");
        let v = content.trim();
        let mut resource = json!({"type":"document"});
        let mut valid = true;
        match class.as_str() {
            "" | "moddocument" => {}
            "modsymlink" | "modweblink" => {
                let target = v
                    .strip_prefix("[[~")
                    .and_then(|s| s.strip_suffix("]]"))
                    .unwrap_or(v);
                if let Ok(t) = target.parse::<u64>()
                    && ids.contains(&t)
                {
                    resource = json!({"type":&class[3..],"target":remap(t).to_string()})
                } else if class == "modweblink"
                    && reqwest::Url::parse(v).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
                {
                    resource = json!({"type":"weblink","target":v})
                } else {
                    valid = false
                }
            }
            "modstaticresource" => {
                let path = v.trim_start_matches('/');
                if path.split('/').all(|s| {
                    !s.is_empty()
                        && !s.starts_with('.')
                        && s.chars().all(|c| c.is_alphanumeric() || "_.-".contains(c))
                }) && [".md", ".txt", ".htm", ".html"]
                    .iter()
                    .any(|e| path.to_lowercase().ends_with(e))
                {
                    resource = json!({"type":"static","target":format!("local/{path}")});
                    warnings.push(format!("Copy {path} to storage/public"))
                } else {
                    valid = false
                }
            }
            _ => valid = false,
        }
        let mime = rows(&data, "content_type")
            .find(|r| num(&r["id"]) == num(&p["content_type"]))
            .map(|r| text(r, "mime_type"))
            .unwrap_or("text/html");
        let format = match mime {
            "text/html" => "default",
            "text/plain" if id != home => "txt",
            "application/json" if id != home => "json",
            "application/xml" | "text/xml" if id != home => "xml",
            _ => {
                valid = false;
                "default"
            }
        };
        if !valid {
            warnings.push(format!(
                "#{id}: unsupported resource or format, saved as draft"
            ));
            resource = json!({"type":"document"})
        }
        let title = if text(p, "pagetitle").is_empty() {
            format!("#{id}")
        } else {
            text(p, "pagetitle").to_owned()
        };
        site["pages"].as_array_mut().unwrap().push(json!({"id":remap(id),"parent":remap(parent),"title":title,"slug":slug,"fields":fields,"template":template,"content":if resource["type"]=="document"{content}else{""},"format":format,"resource":resource,"published":valid&&num(&p["published"])!=0,"deleted":id!=home&&num(&p["deleted"])!=0,"menu":num(&p["hidemenu"])==0,"start":num(&p["pub_date"]),"end":num(&p["unpub_date"])}));
    }
    starter::validated(site.clone())?;
    project::write(Path::new(string(a, "output")?), &project::dump(&site))?;
    Ok(json!({"pages":ids.len(),"warnings":warnings}))
}
