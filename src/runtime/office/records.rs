//! Dynamic values are never parsed as templates. Model definitions are sealed with the release.
use super::*;
use crate::core::Model;
use serde_json::Value;
type Fields = BTreeMap<String, Value>;
fn valid(model: &Model, values: &Fields) -> bool {
    values.keys().all(|k| model.fields.contains_key(k))
        && model.fields.iter().all(|(k, f)| {
            let Some(v) = values.get(k) else {
                return !f.required;
            };
            match f.kind.as_str() {
                "boolean" => v.is_boolean(),
                "integer" => v
                    .as_i64()
                    .is_some_and(|n| n.unsigned_abs() <= 9_007_199_254_740_991),
                "text" => v.as_str().is_some_and(|s| {
                    s.len() <= 4096 && !s.contains('\0') && (!f.required || !s.trim().is_empty())
                }),
                "choice" => v.as_str().is_some_and(|s| f.options.iter().any(|o| o == s)),
                _ => false,
            }
        })
}
pub(super) async fn check(
    db: &mut sqlx::AnyConnection,
    models: &BTreeMap<String, Model>,
) -> Result<()> {
    use futures_util::TryStreamExt;
    for (name, model) in models {
        let mut rows = sqlx::query_scalar::<_, String>(
            "SELECT body FROM terra_records WHERE model=$1 AND published>=0",
        )
        .bind(name)
        .fetch(&mut *db);
        while let Some(body) = rows.try_next().await? {
            ensure!(
                valid(model, &serde_json::from_str(&body)?),
                "Incompatible records for {name}; migrate existing rows before deployment"
            );
        }
    }
    Ok(())
}
pub(super) fn routes() -> Router<Office> {
    Router::new()
        .route("/api/records/{name}", get(public))
        .route("/office/models", get(schemas))
        .route("/office/records/{name}", get(list).post(save))
}
fn data(value: Value) -> Response {
    (
        [
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
        ],
        Json(value),
    )
        .into_response()
}
async fn schemas(State(o): State<Office>, h: HeaderMap) -> Reply {
    let actor = o.auth.actor(&h, now())?;
    if !actor.read() {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(data(
        json!({"models":o.models.as_ref(),"write":actor.write()}),
    ))
}
async fn public(State(o): State<Office>, Path(name): Path<String>) -> Reply {
    let model = o
        .models
        .get(&name)
        .filter(|m| !m.view.is_empty())
        .ok_or(StatusCode::NOT_FOUND)?;
    let rows=sqlx::query_scalar::<_,String>("SELECT body FROM terra_records WHERE model=$1 AND published=1 ORDER BY changed DESC,id DESC LIMIT 100").bind(name).fetch_all(&o.pool).await.map_err(unavailable)?;
    let mut items = Vec::new();
    for body in rows {
        let values: Fields =
            serde_json::from_str(&body).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        if !valid(model, &values) {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
        let item: Vec<_> = model
            .view
            .iter()
            .map(|col| values.get(&col.field))
            .collect();
        items.push(json!(item))
    }
    let tags: Vec<_> = model.view.iter().map(|c| &c.tag).collect();
    Ok(data(json!({"tags":tags,"items":items})))
}
async fn list(State(o): State<Office>, h: HeaderMap, Path(name): Path<String>) -> Reply {
    if !o.auth.actor(&h, now())?.read() {
        return Err(StatusCode::FORBIDDEN);
    }
    if !o.models.contains_key(&name) {
        return Err(StatusCode::NOT_FOUND);
    }
    let rows=sqlx::query_as::<_,(String,i64,String,i64)>("SELECT id,revision,body,published FROM terra_records WHERE model=$1 AND published>=0 ORDER BY changed DESC,id DESC LIMIT 100").bind(name).fetch_all(&o.pool).await.map_err(unavailable)?;
    let mut items = vec![];
    for (id, version, body, published) in rows {
        let fields: Fields =
            serde_json::from_str(&body).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        items.push(json!({"id":id,"version":version,"fields":fields,"published":published==1}))
    }
    Ok(data(json!(items)))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Update {
    #[serde(default)]
    id: Option<String>,
    version: i64,
    fields: Fields,
    published: bool,
    #[serde(default)]
    archive: bool,
}
async fn save(
    State(o): State<Office>,
    h: HeaderMap,
    Path(name): Path<String>,
    Json(input): Json<Update>,
) -> Reply {
    let actor = o.auth.actor(&h, now())?;
    if !actor.write() {
        return Err(StatusCode::FORBIDDEN);
    }
    let model = o.models.get(&name).ok_or(StatusCode::NOT_FOUND)?;
    if !valid(model, &input.fields)
        || input.published && (model.view.is_empty() || input.archive)
        || input.archive && input.id.is_none()
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let state = if input.archive {
        -1_i64
    } else {
        i64::from(input.published)
    };
    let body = json!(input.fields).to_string();
    let time = now();
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let (id, version, action) = if let Some(id) = input.id {
        let changed=sqlx::query("UPDATE terra_records SET revision=revision+1,body=$1,published=$2,changed=$3 WHERE model=$4 AND id=$5 AND revision=$6 AND published>=0").bind(body).bind(state).bind(time).bind(&name).bind(&id).bind(input.version).execute(&mut *tx).await.map_err(unavailable)?;
        if changed.rows_affected() != 1 {
            return Err(StatusCode::CONFLICT);
        }
        (
            id,
            input.version + 1,
            if input.archive { "archive" } else { "update" },
        )
    } else {
        if input.version != 0 {
            return Err(StatusCode::CONFLICT);
        }
        let id = data_encoding::HEXLOWER.encode(&rand::random::<[u8; 16]>());
        sqlx::query("INSERT INTO terra_records(model,id,revision,body,published,changed) VALUES($1,$2,1,$3,$4,$5)").bind(&name).bind(&id).bind(body).bind(state).bind(time).execute(&mut *tx).await.map_err(unavailable)?;
        (id, 1, "create")
    };
    sqlx::query("INSERT INTO terra_record_events(model,id,revision,actor,changed,action) VALUES($1,$2,$3,$4,$5,$6)").bind(name).bind(&id).bind(version).bind(&actor.name).bind(time).bind(action).execute(&mut *tx).await.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(data(json!({"id":id,"version":version})))
}
