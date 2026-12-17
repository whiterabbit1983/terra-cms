use super::*;
use collections::check;
pub(super) fn remove(a: &mut V, k: &str) -> V {
    a.as_object_mut().unwrap().remove(k).unwrap_or_default()
}
pub(super) fn merge(a: &mut V, v: &V) -> Result<()> {
    if v.is_null() {
        return Ok(());
    }
    a.as_object_mut()
        .context("Expected object")?
        .extend(v.as_object().context("Expected map")?.clone());
    Ok(())
}
pub(super) async fn detail(api: &mut http::Api, a: &V) -> Result<V> {
    let id = &a["id"];
    api.get(&format!("v1/pages/{id}"), json!({})).await
}
pub(super) async fn run(api: &mut http::Api, n: &str, mut a: V, confirm: bool) -> Result<V> {
    if matches!(n, "page.list" | "page.get") {
        let fields = remove(&mut a, "fields");
        let filter = |p: &mut V| {
            if let Some(f) = fields.as_str().filter(|s| !s.is_empty())
                && let Some(m) = p.as_object_mut()
            {
                m.retain(|k, _| f.split(',').any(|x| x == k))
            }
        };
        if n == "page.get" {
            let mut d = detail(api, &a).await?;
            filter(&mut d["page"]);
            return Ok(d);
        }
        let mut d = api.get("v1/pages", a).await?;
        for p in d["pages"].as_array_mut().context("Missing pages")? {
            filter(p)
        }
        return Ok(d);
    }
    if matches!(n, "page.create" | "draft.create") {
        let d = api
            .get("v1/pages", json!({"limit":1,"allocate":true}))
            .await?;
        check(&d, &a)?;
        let id = d["next_id"].as_u64().context("No available IDs")?;
        remove(&mut a, "version");
        a["id"] = json!(id);
        a["menu"] = json!(false);
        a["published"] = json!(false);
        if a["fields"].is_null() {
            a["fields"] = json!({})
        }
        let version = api
            .post(
                "v1/pages",
                json!({"action":"save","version":d["version"],"page":a}),
            )
            .await?;
        return Ok(json!({"version":version,"id":id}));
    }
    if matches!(n, "page.delete" | "bulk.batch") {
        let cmd = if n == "page.delete" {
            a["ids"] = json!([a["id"]]);
            remove(&mut a, "id");
            json!("trash")
        } else {
            remove(&mut a, "action")
        };
        a["command"] = cmd;
        a["action"] = json!("batch");
        return api.post("v1/pages", a).await;
    }
    let mut d = detail(api, &a).await?;
    check(&d, &a)?;
    let p = &mut d["page"];
    match n {
        "draft.edit" => {
            ensure!(
                p["published"] == false
                    && p["deleted"] != true
                    && ["start", "end"]
                        .iter()
                        .all(|k| p[*k].as_u64().unwrap_or(0) == 0),
                "Draft only"
            );
            p["content"] = a["content"].take()
        }
        "page.update" => {
            let patch = &a["patch"];
            ensure!(
                confirm || patch.get("published").is_none(),
                "CONFIRM_REQUIRED: publication"
            );
            ensure!(
                patch.as_object().is_some_and(|m| !m.is_empty()
                    && ["id", "deleted", "restricted"]
                        .iter()
                        .all(|k| !m.contains_key(*k))),
                "Invalid patch"
            );
            merge(p, patch)?
        }
        "translation.link" => {
            p["lang"] = a["lang"].take();
            if a["group"] == "" {
                remove(&mut p["fields"], "translation");
            } else {
                p["fields"]["translation"] = a["group"].take()
            }
        }
        "schedule.window" => {
            for k in ["start", "end"] {
                p[k] = a[k].take()
            }
        }
        "seo.update" => {
            merge(&mut p["seo"], &a["properties"])?;
            for k in ["title", "description"] {
                if a[k].is_string() {
                    p["seo"][k] = a[k].take()
                }
            }
        }
        "page.preview" => {
            for k in ["title", "content"] {
                if a[k].is_null() {
                    a[k] = p[k].clone()
                }
            }
            let out = remove(&mut a, "output");
            a["version"] = d["version"].clone();
            let r = api.post("v1/proof", a).await?;
            if let Some(path) = out.as_str() {
                crate::installation::private_file(path, string(&r, "html")?.as_bytes())?;
                return Ok(json!({"output":out,"version":d["version"]}));
            }
            return Ok(r);
        }
        _ => bail!("Unknown page operation"),
    }
    api.post(
        "v1/pages",
        json!({"action":"save","version":a["version"],"page":p}),
    )
    .await
}
