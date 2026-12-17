use super::*;
pub(super) fn check(site: &V, a: &V) -> Result<()> {
    ensure!(
        a["version"].is_null() || site["version"] == a["version"],
        "VERSION_CONFLICT: reload current revision"
    );
    Ok(())
}
pub(super) async fn run(api: &mut http::Api, op: &V, n: &str, a: &V) -> Result<V> {
    let key = string(op, "collection")?;
    let verb = n.split_once('.').unwrap().1;
    let name = a["name"].as_str().unwrap_or("");
    let element = op["element"] == true;
    let source = || -> Result<V> {
        match (a["source"].as_str(), a["file"].as_str()) {
            (Some(t), None) => Ok(json!(t)),
            (None, Some(f)) => Ok(json!(std::fs::read_to_string(f)?)),
            _ => bail!("Provide source or file"),
        }
    };
    if element && matches!(verb, "get" | "list" | "update") {
        let path = format!("{key}:{name}");
        return api.post("v1/elements",match verb{
 "list"=>json!({"action":"list","query":path,"offset":a["offset"]}),
 "get"=>json!({"action":"read","key":path}),
 _=>json!({"action":"save","key":path,"version":a["version"],"source":source()?})
 }).await;
    }
    let mut site = api.get("site", json!({})).await?;
    check(&site, a)?;
    match verb {
        "list" => {
            return Ok(
                json!({"version":site["version"],"keys":site[key].as_object().into_iter().flat_map(|m|m.keys()).collect::<Vec<_>>()}),
            );
        }
        "get" => {
            return Ok(
                json!({"version":site["version"],"value":site[key].get(name).context("Not found")?}),
            );
        }
        "delete" => {
            site[key]
                .as_object_mut()
                .and_then(|m| m.remove(name))
                .context("Not found")?;
        }
        "set" => site[key][name] = a["value"].clone(),
        "create" => {
            ensure!(site[key].get(name).is_none(), "Already exists");
            site[key][name] = source()?
        }
        _ => bail!("Invalid collection operation"),
    }
    api.post("site", site).await
}
