use super::*;
use project::*;
use std::path::Path;
pub(super) fn read(p: &Path) -> Result<String> {
    ensure!(
        !p.is_symlink() && p.is_file() && p.metadata()?.len() <= 64_000_000,
        "Expected regular file"
    );
    Ok(std::fs::read_to_string(p)?)
}
pub(super) fn load(p: &Path) -> Result<V> {
    Ok(serde_json::from_str(&read(p)?)?)
}
pub(super) fn scan(p: &Path) -> Result<(V, Files, Files, V)> {
    ensure!(
        !p.is_symlink() && !p.join(".terra").is_symlink(),
        "Unsafe workspace"
    );
    let info = load(&p.join("terra.yaml"))?;
    let v2 = info["format"] == 2 && info["local"] == true;
    ensure!(v2 || info["format"] == 1, "Unknown workspace format");
    let mut local = Files::new();
    local.insert("site.json".into(), read(&p.join("site.json"))?);
    if v2 {
        for name in source::POLICIES {
            let path = p.join(name);
            ensure!(!path.is_symlink(), "Unsafe project policy");
            if path.try_exists()? {
                local.insert(name.into(), read(&path)?);
            }
        }
        for path in ["pages", "components"] {
            source::walk(p, path, 0, &mut local)?
        }
    }
    for (kind, ext) in TYPES.into_iter().chain([("locales", "json")]) {
        if v2 && kind == "pages" || !v2 && kind == "locales" {
            continue;
        }
        let dir = p.join(kind);
        ensure!(!dir.is_symlink(), "Unsafe folder");
        if !dir.try_exists()? {
            continue;
        }
        for file in std::fs::read_dir(dir)? {
            let path = file?.path();
            if path.extension().and_then(|v| v.to_str()) == Some(ext) {
                let leaf = path.file_name().unwrap().to_str().context("UTF-8")?;
                local.insert(format!("{kind}/{leaf}"), read(&path)?);
            }
        }
    }
    let file = p.join(".terra/state.json");
    let (state, old) = if v2 && !file.try_exists()? {
        let base = source::assemble(&local, &info)?;
        (json!({"project":info,"base":base}), Files::new())
    } else {
        let state = load(&file)?;
        ensure!(
            state["project"] == info,
            "WRONG_PROJECT: descriptor mismatch"
        );
        let old = if v2 {
            let policies = state
                .get("policies")
                .cloned()
                .map(serde_json::from_value::<Files>)
                .transpose()?
                .unwrap_or_default();
            source::baseline(state["base"].clone(), &policies)?
        } else {
            render(&state["base"])?
        };
        ensure!(hashes(&old) == state["hashes"], "Base checksum mismatch");
        (state, old)
    };
    let mut delta = vec![];
    for k in old
        .keys()
        .chain(local.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        if old.get(k) != local.get(k) {
            let kind = if !old.contains_key(k) {
                "added"
            } else if !local.contains_key(k) {
                "missing"
            } else {
                "modified"
            };
            delta.push(json!({"path":k,"change":kind}))
        }
    }
    Ok((state, old, local, V::Array(delta)))
}
pub(super) fn inspect(n: &str, a: &V) -> Result<V> {
    let root = Path::new(string(a, "directory")?);
    let (data, old, local, changes) = scan(root)?;
    if n == "project.info" {
        return Ok(data["project"].clone());
    }
    if n == "status" {
        return Ok(json!({"version":data["base"]["version"],"changes":changes}));
    }
    let mut diff = String::new();
    for row in changes.as_array().unwrap() {
        let key = string(row, "path")?;
        if a["path"].is_null() || a["path"] == key {
            diff.push_str(&history::diff(
                key,
                old.get(key).map_or("", String::as_str),
                local.get(key).map_or("", String::as_str),
            ))
        }
    }
    Ok(json!(diff))
}
