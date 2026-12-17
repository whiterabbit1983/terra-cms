use super::*;
use project::*;
use std::path::Path;
pub(super) fn parse(raw: &str) -> Result<V> {
    let (header, body) = raw
        .strip_prefix("---\n")
        .and_then(|v| v.split_once("\n---\n"))
        .context("Missing JSON front matter")?;
    let mut page: V = serde_json::from_str(header)?;
    ensure!(
        page.is_object() && page.get("content").is_none(),
        "Invalid page header"
    );
    page["content"] = json!(body);
    Ok(page)
}
pub(super) fn proposal(mut site: V, old: &Files, local: &Files, delta: &V) -> Result<V> {
    let changes = delta.as_array().unwrap();
    ensure!(!changes.is_empty(), "Nothing to apply");
    let ids: BTreeMap<u64, usize> = site["pages"]
        .as_array()
        .context("Pages")?
        .iter()
        .enumerate()
        .filter_map(|(i, p)| Some((p["id"].as_u64()?, i)))
        .collect();
    let mut last = *ids.keys().next_back().context("No root")?;
    for row in changes {
        let name = string(row, "path")?;
        let text = local
            .get(name)
            .context("Restore missing files; deletion requires a separate operation")?;
        if name == "site.json" {
            let config: V = serde_json::from_str(text)?;
            let base: V = serde_json::from_str(&old[name])?;
            ensure!(
                config
                    .as_object()
                    .context("Site config")?
                    .keys()
                    .eq(base.as_object().unwrap().keys()),
                "Unexpected site keys"
            );
            pages::merge(&mut site, &config)?;
        } else if name.starts_with("pages/") {
            let page = parse(text)?;
            if let Some(raw) = old.get(name) {
                let id = parse(raw)?["id"].as_u64().context("ID")?;
                ensure!(
                    page["id"] == id && page["deleted"] != true && page["restricted"] != true,
                    "Page identity changed"
                );
                pages::merge(
                    &mut site["pages"][*ids.get(&id).context("Unknown ID")?],
                    &page,
                )?;
            } else {
                ensure!(
                    ["id", "deleted", "restricted"]
                        .iter()
                        .all(|k| page.get(*k).is_none()),
                    "New pages must omit id, deleted and restricted"
                );
                last = last.checked_add(1).context("ID exhausted")?;
                let mut new = json!({"id":last,"parent":1,"menu":false,"fields":{},"template":"Base","published":false});
                pages::merge(&mut new, &page)?;
                site["pages"].as_array_mut().unwrap().push(new);
            }
        } else {
            let (kind, leaf) = name.split_once('/').context("Source path")?;
            let (stem, ext) = leaf.rsplit_once('.').context("Source extension")?;
            let key = reqwest::Url::parse(&format!("https://localhost/?key={stem}"))?
                .query_pairs()
                .next()
                .context("Key")?
                .1
                .into_owned();
            ensure!(
                TYPES.contains(&(kind, ext)) && filename(kind, &key, ext)? == name,
                "Noncanonical source path"
            );
            site[kind][&key] = if ext == "json" {
                serde_json::from_str(text)?
            } else {
                json!(text)
            }
        }
    }
    Ok(site)
}
pub(super) async fn run(api: &mut http::Api, n: &str, a: &V, confirm: bool) -> Result<V> {
    let (mut data, old, local, delta) = scan::scan(Path::new(string(a, "directory")?))?;
    let project = identity(api);
    ensure!(
        project == data["project"],
        "WRONG_PROJECT: origin or identity changed"
    );
    let site = proposal(data["base"].take(), &old, &local, &delta)?;
    let checksum = assets::sha(dump(&site).as_bytes());
    if n == "apply" || (n == "push" && a["file"].is_string() && a["dry_run"] != true) {
        ensure!(confirm, "CONFIRM_REQUIRED: review first");
        let r = scan::load(Path::new(string(a, "file")?))?;
        ensure!(
            r["version"] == site["version"]
                && r["project"] == project
                && r["files"] == delta
                && r["checksum"] == checksum
                && r["approval"].is_object(),
            "PLAN_CHANGED: review changes again"
        );
        let version = api
            .post("v1/plan", json!({"site":site,"approval":r["approval"]}))
            .await?;
        ensure!(version.is_u64(), "NOT_COMMITTED: expected revision");
        return Ok(json!({"version":version,"refresh":"pull into a fresh directory"}));
    }
    let mut record = api.post("v1/plan", json!({"site":site})).await?;
    pages::merge(
        &mut record,
        &json!({"project":project,"files":delta,"checksum":checksum}),
    )?;
    if let Some(out) = a["output"].as_str().or(a["file"].as_str()) {
        write(Path::new(out), &dump(&record))?
    }
    Ok(record)
}
