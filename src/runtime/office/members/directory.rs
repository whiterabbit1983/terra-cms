//! Membership is separate from office credentials. No password hashes, addresses or tokens in this view.
use super::*;

pub(super) fn routes() -> Router<Office> {
    Router::new()
        .route("/office/members", get(list))
        .route("/office/members/{id}", post(update))
        .route("/office/members/{id}/events", get(events))
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Cursor {
    after: String,
}
async fn list(
    State(o): State<Office>,
    h: HeaderMap,
    axum::extract::Query(cursor): axum::extract::Query<Cursor>,
) -> Reply {
    if !o.auth.actor(&h, now())?.owner() {
        return Err(StatusCode::FORBIDDEN);
    }
    if !cursor.after.is_empty() && !secret(&cursor.after) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut rows=sqlx::query_as::<_,(String,String,i64,i64,i64,i64)>("SELECT id,display,created,disabled,COALESCE((SELECT MAX(revision) FROM terra_member_admin a WHERE a.member=m.id),0),(SELECT COUNT(*) FROM terra_member_sessions s WHERE s.member=m.id AND s.expires>$1) FROM terra_members m WHERE m.id>$2 ORDER BY m.id LIMIT 101").bind(now()).bind(cursor.after).fetch_all(&o.pool).await.map_err(unavailable)?;
    let next = if rows.len() > 100 {
        Some(
            rows[99]
                .0
                .parse()
                .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?,
        )
    } else {
        None
    };
    rows.truncate(100);
    let mut response=data(serde_json::Value::Array(rows.into_iter().map(|(id,display,created,disabled,version,sessions)|json!({"id":id,"display":display,"created":created,"disabled":disabled!=0,"version":version,"sessions":sessions})).collect()));
    if let Some(id) = next {
        response.headers_mut().insert("x-terra-after", id);
    }
    Ok(response)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    version: i64,
    action: String,
}
async fn update(
    State(o): State<Office>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(change): Json<Change>,
) -> Reply {
    same_origin(&h)?;
    let actor = o.auth.actor(&h, now())?;
    if !actor.owner() {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let disabled = sqlx::query_scalar::<_, i64>(
        "UPDATE terra_members SET disabled=disabled WHERE id=$1 RETURNING disabled",
    )
    .bind(&id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable)?
    .ok_or(StatusCode::NOT_FOUND)?;
    let version = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(MAX(revision),0) FROM terra_member_admin WHERE member=$1",
    )
    .bind(&id)
    .fetch_one(&mut *tx)
    .await
    .map_err(unavailable)?;
    if change.version != version {
        return Err(StatusCode::CONFLICT);
    }
    let target = match change.action.as_str() {
        "suspend" if disabled == 0 => 1,
        "enable" if disabled == 1 => 0,
        "revoke" => disabled,
        _ => return Err(StatusCode::UNPROCESSABLE_ENTITY),
    };
    sqlx::query("UPDATE terra_members SET disabled=$1 WHERE id=$2")
        .bind(target)
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    for sql in [
        "DELETE FROM terra_member_sessions WHERE member=$1",
        "DELETE FROM terra_member_proofs WHERE member=$1",
    ] {
        sqlx::query(sql)
            .bind(&id)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
    }
    sqlx::query("INSERT INTO terra_member_admin(member,revision,actor,action,changed) VALUES($1,$2,$3,$4,$5)").bind(id).bind(version+1).bind(&actor.name).bind(change.action).bind(now()).execute(&mut *tx).await.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
async fn events(State(o): State<Office>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    if !o.auth.actor(&h, now())?.audit() {
        return Err(StatusCode::FORBIDDEN);
    }
    let rows=sqlx::query_as::<_,(i64,String,String,i64)>("SELECT revision,actor,action,changed FROM terra_member_admin WHERE member=$1 ORDER BY revision DESC LIMIT 100").bind(id).fetch_all(&o.pool).await.map_err(unavailable)?;
    Ok(data(serde_json::Value::Array(rows.into_iter().map(|(version,actor,action,changed)|json!({"version":version,"actor":actor,"action":action,"changed":changed})).collect())))
}
