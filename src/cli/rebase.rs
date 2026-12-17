use super::*;
use project::*;
use std::path::Path;
pub(super) async fn run(api: &mut http::Api, a: &V) -> Result<V> {
    let (data, base, local, delta) = scan::scan(Path::new(string(a, "directory")?))?;
    ensure!(
        identity(api) == data["project"],
        "WRONG_PROJECT: different actor"
    );
    let site = api.get("site", json!({})).await?;
    let remote = render(&site)?;
    let mut edits = Files::new();
    for row in delta.as_array().unwrap() {
        let k = string(row, "path")?;
        let Some(value) = local.get(k) else {
            bail!("MERGE_CONFLICT: missing {k}")
        };
        if remote.get(k) == Some(value) {
            continue;
        }
        ensure!(remote.get(k) == base.get(k), "MERGE_CONFLICT: {k}");
        edits.insert(k.to_owned(), value.clone());
    }
    checkout(api, Path::new(string(a, "into")?), site, edits)
}
