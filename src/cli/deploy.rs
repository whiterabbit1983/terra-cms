use super::*;
use std::path::Path;
pub(super) fn bundle(a: &V) -> Result<V> {
    let root = Path::new(string(a, "directory")?);
    let desc = scan::load(&root.join("terra.yaml"))?;
    ensure!(
        desc["local"] == true,
        "Bundle only local starters; use plan/apply for remote checkouts"
    );
    let site = starter::load(root)?;
    let raw = project::dump(&json!({"format":"terra-seed-v1","site":site}));
    let out = Path::new(string(a, "output")?);
    project::write(out, &raw)?;
    Ok(json!({"file":out,"sha256":assets::sha(raw.as_bytes()),"pages":site.pages.len()}))
}
pub(super) fn verify(a: &V) -> Result<crate::Site> {
    let raw = scan::read(Path::new(string(a, "file")?))?;
    ensure!(
        a["sha256"] == assets::sha(raw.as_bytes()),
        "Digest mismatch"
    );
    let mut data: V = serde_json::from_str(&raw)?;
    ensure!(data["format"] == "terra-seed-v1", "Unknown seed format");
    starter::validated(data["site"].take())
}
