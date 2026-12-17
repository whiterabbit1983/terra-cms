use super::*;
use pages::remove;
pub(super) async fn run(api: &mut http::Api, n: &str, mut a: V) -> Result<V> {
    let (kind, verb) = n.split_once('.').context("Unknown command")?;
    let route = match kind {
        "agent" => match verb {
            "create" => {
                a["action"] = json!("agent");
                "action"
            }
            "access" => {
                return api
                    .post(
                        "staff",
                        json!({"action":"directory","command":{"op":"list"}}),
                    )
                    .await;
            }
            "restrict" | "revoke" => {
                ensure!(
                    string(&a, "name")?.starts_with("agent:"),
                    "Agent name required"
                );
                if verb == "restrict" {
                    return api.post("staff",json!({"action":"directory","command":{"op":"personal","owner":a["name"],"deny":a["deny"],"token":a["token"]}})).await;
                }
                a["action"] = json!("revoke");
                "action"
            }
            _ => bail!("Unknown agent operation"),
        },
        "review" | "schedule" => {
            a["action"] = json!(match verb {
                "publish" if kind == "schedule" => "schedule",
                v => v,
            });
            if verb == "calendar" {
                a["from"] = remove(&mut a, "start");
                a["page"] = json!(1)
            }
            "editorial"
        }
        "policy" => {
            a["action"] = json!("inspect");
            "staff"
        }
        "element" => {
            a["action"] = json!(verb);
            "v1/elements"
        }
        "theme" => {
            a["action"] = json!(verb);
            "components"
        }
        "section" => {
            if verb == "composition" {
                "v1/composition"
            } else {
                a["data"] = json!(remove(&mut a, "blocks").to_string());
                "v1/shared"
            }
        }
        "index" => {
            return Ok(
                api.post("action", json!({"action":"dashboard"})).await?["search_index"].take(),
            );
        }
        "links" => return api.post("action", json!({"action":"link_audit"})).await,
        "search" => {
            a["filter"] = json!({"q":remove(&mut a,"q"),"body":remove(&mut a,"body")});
            "v1/table"
        }
        "site" => match verb {
            "summary" => {
                let d = api
                    .get("v1/tree", json!({"parent":1,"limit":a["limit"]}))
                    .await?;
                return Ok(
                    json!({"actor":api.user,"version":d["version"],"children":d["total"],"sample":d["pages"],"next":d["next"]}),
                );
            }
            "info" => {
                let d = api.get("v1/pages", json!({"limit":1})).await?;
                return Ok(json!({"user":api.user,"version":d["version"],"url":api.url}));
            }
            "snapshot" => return api.get("site", json!({})).await,
            "validate" => {
                a = api.get("site", json!({})).await?;
                "preflight"
            }
            "preview" => {
                a["site"] = api.get("site", json!({})).await?;
                "preview"
            }
            _ => bail!("Unknown site action"),
        },
        _ => bail!("Unknown manager action"),
    };
    api.post(route, a).await
}
