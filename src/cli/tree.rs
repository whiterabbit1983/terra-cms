use super::*;
use pages::remove;
async fn expand(api: &mut http::Api, q: V, depth: u64, budget: &mut usize) -> Result<V> {
    let mut d = api.get("v1/tree", q.clone()).await?;
    let version = d["version"].clone();
    let pages = d["pages"].as_array_mut().context("Missing tree")?;
    *budget = budget
        .checked_sub(pages.len())
        .context("Narrow tree query")?;
    if depth > 1 {
        for p in pages {
            if p["children"] == true || p["children"].as_u64().unwrap_or(0) > 0 {
                p["subtree"] = Box::pin(expand(
                    api,
                    json!({"parent":p["id"],"limit":q["limit"],"version":version}),
                    depth - 1,
                    budget,
                ))
                .await?;
            }
        }
    }
    Ok(d)
}
pub(super) async fn run(api: &mut http::Api, n: &str, mut a: V) -> Result<V> {
    match n {
        "tree.show" => {
            let d = remove(&mut a, "depth").as_u64().context("Invalid depth")?;
            ensure!((1..=32).contains(&d), "Depth 1..32");
            a["parent"] = remove(&mut a, "root");
            return expand(api, a, d, &mut 500).await;
        }
        "tree.actions" => {
            return api
                .get(&format!("v1/tree-actions/{}", a["id"]), json!({}))
                .await;
        }
        "tree.move" => {
            a["action"] = json!("place");
            return api.post("v1/pages", a).await;
        }
        "tree.import" | "tree.export" => {
            a["action"] = json!(&n[5..]);
            return api.post("v1/branches", a).await;
        }
        "trash.list" => return api.post("v1/trash", a).await,
        "bulk.tasks" => return api.post("v1/tasks", a).await,
        "bulk.cancel" => return api.post("v1/tasks", json!({"cancel":a["id"]})).await,
        "bulk.apply" => {
            let mut req = remove(&mut a, "request");
            req["compact"] = json!(true);
            req["approval"] = a["approval"].take();
            return api
                .post(
                    if a["background"] == true {
                        "v1/queue"
                    } else {
                        "v1/grid"
                    },
                    req,
                )
                .await;
        }
        "bulk.plan" => {
            if a["ids"].is_null() {
                a["ids"] = json!([])
            }
            if a.get("filter").is_none() {
                a["filter"] = V::Null
            }
        }
        "tree.copy" | "trash.purge" | "trash.restore" => {
            let id = remove(&mut a, "id");
            let v = remove(&mut a, "version");
            a["action"] = json!(n.split_once('.').unwrap().1);
            a = json!({"version":v,"ids":[id],"change":a})
        }
        _ => bail!("Unknown tree command"),
    }
    a["compact"] = json!(true);
    let mut r = api.post("v1/grid", a.clone()).await?;
    r["request"] = a;
    Ok(r)
}
