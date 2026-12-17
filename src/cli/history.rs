use super::*;
pub(super) fn diff(name: &str, old: &str, new: &str) -> String {
    if old == new {
        return String::new();
    }
    let l: Vec<_> = old.split_inclusive('\n').collect();
    let r: Vec<_> = new.split_inclusive('\n').collect();
    let pre = l.iter().zip(&r).take_while(|(a, b)| a == b).count();
    let post = l[pre..]
        .iter()
        .rev()
        .zip(r[pre..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let mut out = format!(
        "--- a/{name}\n+++ b/{name}\n@@ -{},{} +{},{} @@\n",
        pre + 1,
        l.len() - pre - post,
        pre + 1,
        r.len() - pre - post
    );
    for (prefix, lines) in [('-', l), ('+', r)] {
        for line in &lines[pre..lines.len() - post] {
            out.push(prefix);
            out.push_str(line);
            if !line.ends_with('\n') {
                out.push_str("\n\\ No newline at end of file\n")
            }
        }
    }
    out
}
async fn revision(api: &mut http::Api, id: &V, v: &V) -> Result<V> {
    let req = if id.is_null() {
        json!({"action":"revision","version":v})
    } else {
        json!({"action":"page_revision","version":v,"id":id})
    };
    api.post("action", req).await
}
pub(super) async fn run(api: &mut http::Api, n: &str, a: &V) -> Result<V> {
    let id = &a["id"];
    if n == "seo.audit" {
        let d = api.get("site", json!({})).await?;
        let mut result = json!({"version":d["version"],"fields":{}});
        for key in ["title", "description"] {
            let mut map = BTreeMap::<String, Vec<V>>::new();
            for p in d["pages"].as_array().context("Pages")? {
                if p["published"] != true
                    || p["restricted"] == true
                    || p["deleted"] == true
                    || p["seo"]["noindex"] == true
                {
                    continue;
                }
                let label =
                    p["seo"][key]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or(if key == "title" {
                            string(p, "title")?
                        } else {
                            ""
                        });
                map.entry(label.trim().to_lowercase())
                    .or_default()
                    .push(p["id"].clone());
            }
            result["fields"][key] = json!({"missing":map.remove("").unwrap_or_default(),"duplicates":map.into_values().filter(|v|v.len()>1).collect::<Vec<_>>()});
        }
        return Ok(result);
    }
    if n == "revision.get" {
        return revision(api, id, &a["version"]).await;
    }
    if n == "revision.diff" {
        let l = revision(api, id, &a["left"]).await?;
        let r = revision(api, id, &a["right"]).await?;
        return Ok(json!(
            diff("revision", &format!("{l:#}"), &format!("{r:#}"))
                .lines()
                .collect::<Vec<_>>()
        ));
    }
    let mut data = api
        .post(
            "action",
            if id.is_null() {
                json!({"action":"history"})
            } else {
                json!({"action":"page_history","id":id,"before":a["before"]})
            },
        )
        .await?;
    if n == "revision.list" {
        return Ok(data);
    }
    let since = a["since"].as_u64().context("Invalid cursor")?;
    let limit = a["limit"]
        .as_u64()
        .filter(|n| (1..=50).contains(n))
        .context("Limit 1..50")? as usize;
    let rows = data.as_array_mut().context("History")?;
    rows.reverse();
    let gap = rows
        .first()
        .is_some_and(|r| r["version"].as_u64().unwrap_or_default() > since.saturating_add(1));
    rows.retain(|r| r["version"].as_u64().unwrap_or_default() > since);
    let more = rows.len() > limit;
    rows.truncate(limit);
    Ok(json!({"changes":rows,"gap":gap,"more":more}))
}
