use super::*;
pub(super) async fn run(api: &mut http::Api, n: &str, mut a: V) -> Result<V> {
    let id = &a["id"];
    if n == "block.schema" {
        return api.get(&format!("v1/blocks/{id}"), json!({})).await;
    }
    if n == "tv.assign" {
        ensure!(
            (a["reset"] == true) == a["value"].is_null(),
            "Specify value or reset"
        );
        a["action"] = json!("tv");
        return api.post("v1/pages", a).await;
    }
    let field = string(&a, "field")?;
    let mut list = if n == "block.import" {
        a["blocks"].clone()
    } else {
        let d = pages::detail(api, &a).await?;
        collections::check(&d, &a)?;
        let raw = d["page"]["fields"][field]
            .as_str()
            .filter(|x| !x.is_empty())
            .unwrap_or("[]");
        let value: V = serde_json::from_str(raw)?;
        if n == "block.list" {
            return Ok(json!({"blocks":value,"version":d["version"]}));
        }
        value
    };
    let items = list.as_array_mut().context("Expected array")?;
    match n {
        "block.import" => {}
        "block.add" => items.push(a["block"].clone()),
        "block.remove" | "block.move" => {
            let i = a["index"].as_u64().context("Missing index")? as usize;
            ensure!(i < items.len(), "Invalid index");
            let item = items.remove(i);
            if n == "block.move" {
                let j = a["target"].as_u64().context("Invalid target")? as usize;
                ensure!(j <= items.len(), "Invalid target");
                items.insert(j, item)
            }
        }
        _ => bail!("Invalid operation"),
    }
    api.post("v1/pages",json!({"action":"tv","ids":[id],"version":a["version"],"name":field,"value":list.to_string(),"reset":false})).await
}
