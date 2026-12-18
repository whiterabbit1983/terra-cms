use super::*;
use assets::sha;
use std::{fs, path::Path};
pub(super) type Files = BTreeMap<String, String>;
pub(super) const TYPES: [(&str, &str); 12] = [
    ("pages", "md"),
    ("templates", "html"),
    ("chunks", "html"),
    ("snippets", "rhai"),
    ("plugins", "rhai"),
    ("variables", "json"),
    ("models", "json"),
    ("block_library", "json"),
    ("webforms", "json"),
    ("contexts", "json"),
    ("themes", "json"),
    ("settings", "json"),
];
pub(super) fn filename(kind: &str, key: &str, ext: &str) -> Result<String> {
    let mut leaf = String::new();
    for b in key.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            leaf.push(b as char)
        } else {
            leaf.push_str(&format!("%{b:02X}"))
        }
    }
    ensure!(
        !leaf.starts_with('.') && (1..=240).contains(&leaf.len()),
        "Unsupported filename"
    );
    Ok(format!("{kind}/{leaf}.{ext}"))
}
pub(super) fn dump(v: &V) -> String {
    format!("{v:#}\n")
}
pub(super) fn render(site: &V) -> Result<Files> {
    let mut out = Files::new();
    let mut config = json!({});
    for (k, values) in site.as_object().context("Site object")? {
        if matches!(k.as_str(), "version" | "element_access") {
            continue;
        }
        if k == "pages" {
            for p in values.as_array().context("Pages")? {
                if p["restricted"] == true || p["deleted"] == true {
                    continue;
                }
                let id = p["id"].as_u64().context("ID")?;
                let mut meta = p.clone();
                let body = pages::remove(&mut meta, "content");
                out.insert(
                    format!("pages/{id}.md"),
                    format!("---\n{meta:#}\n---\n{}", body.as_str().context("Body")?),
                );
            }
        } else if let Some((_, ext)) = TYPES.iter().find(|(kind, _)| *kind == k) {
            for (key, v) in values.as_object().context("Source map")? {
                out.insert(
                    filename(k, key, ext)?,
                    if *ext == "json" {
                        dump(v)
                    } else {
                        v.as_str().context("Source")?.into()
                    },
                );
            }
        } else {
            config[k] = values.clone()
        }
    }
    out.insert("site.json".into(), dump(&config));
    Ok(out)
}
pub(super) fn write(p: &Path, v: &str) -> Result<()> {
    ensure!(
        !p.parent().is_some_and(Path::is_symlink),
        "Unsafe directory"
    );
    crate::installation::private_file(p.to_str().context("UTF-8 path")?, v.as_bytes())?;
    Ok(())
}
pub(super) fn mkdir(p: &Path) -> Result<()> {
    ensure!(!p.is_symlink(), "Unsafe directory");
    let mut dir = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        dir.mode(0o700);
    }
    dir.recursive(true).create(p)?;
    Ok(())
}
pub(super) fn hashes(files: &Files) -> V {
    json!(
        files
            .iter()
            .map(|(k, v)| (k, sha(v.as_bytes())))
            .collect::<BTreeMap<_, _>>()
    )
}
pub(super) fn identity(api: &http::Api) -> V {
    json!({"format":1,"actor":api.user,"url":api.url})
}
pub(super) fn checkout(api: &http::Api, p: &Path, site: V, edits: Files) -> Result<V> {
    create(identity(api), p, site, edits, Files::new())
}
pub(super) fn create(project: V, p: &Path, site: V, edits: Files, policies: Files) -> Result<V> {
    let files = if project["format"] == 2 {
        source::baseline(site.clone(), &policies)?
    } else {
        render(&site)?
    };
    mkdir(p)?;
    ensure!(fs::read_dir(p)?.next().is_none(), "Use an empty directory");
    let dir = p.join(".terra");
    mkdir(&dir)?;
    write(
        &p.join(".gitignore"),
        ".terra/\n*.plan\ndist/\n.env\n*.key\n*.pem\n*.sqlite*\n",
    )?;
    write(&p.join("terra.yaml"), &dump(&project))?;
    let count = files.len();
    let version = site["version"].clone();
    let mut state = json!({"project":project,"base":site,"hashes":hashes(&files)});
    if !policies.is_empty() {
        state["policies"] = json!(policies);
    }
    for (k, v) in files.into_iter().chain(edits.clone()).collect::<Files>() {
        let dest = p.join(k);
        mkdir(dest.parent().unwrap())?;
        write(&dest, &v)?
    }
    write(&dir.join("state.json"), &dump(&state))?;
    Ok(
        json!({"directory":p.canonicalize()?,"version":version,"files":count,"reapplied":edits.keys().collect::<Vec<_>>()}),
    )
}
