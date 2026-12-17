use super::*;
pub(super) fn routes() -> Router<Office> {
    Router::new()
        .route("/api/comments/{page}", get(public).post(create))
        .route("/office/comments", get(queue))
        .route("/office/comments/{id}", post(moderate))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Comment {
    body: String,
}
async fn create(
    State(o): State<Office>,
    h: HeaderMap,
    Path(page): Path<u32>,
    Json(input): Json<Comment>,
) -> Reply {
    if !o.discussions.contains(&page) {
        return Err(StatusCode::NOT_FOUND);
    }
    members::same_origin(&h)?;
    let member = members::current(&o, &h)
        .await?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let body = input.body.trim();
    if body.is_empty() || body.chars().count() > 2000 || body.contains('\0') {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let id = data_encoding::HEXLOWER.encode(&rand::random::<[u8; 16]>());
    sqlx::query("INSERT INTO terra_comments(id,page,member,body,created,status,revision) VALUES($1,$2,$3,$4,$5,'pending',1)").bind(&id).bind(i64::from(page)).bind(member).bind(body).bind(now()).execute(&o.pool).await.map_err(unavailable)?;
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({"id":id,"status":"pending"})),
    )
        .into_response())
}
async fn public(State(o): State<Office>, Path(page): Path<u32>) -> Reply {
    if !o.discussions.contains(&page) {
        return Err(StatusCode::NOT_FOUND);
    }
    let rows=sqlx::query_as::<_,(String,String,i64)>("SELECT m.display,c.body,c.created FROM terra_comments c JOIN terra_members m ON c.member=m.id WHERE c.page=$1 AND c.status='published' AND m.disabled=0 ORDER BY c.created DESC,c.id DESC LIMIT 100").bind(i64::from(page)).fetch_all(&o.pool).await.map_err(unavailable)?;
    let rows: Vec<_> = rows
        .into_iter()
        .map(|(display, body, created)| json!({"display":display,"body":body,"created":created}))
        .collect();
    Ok((
        [
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
        ],
        Json(rows),
    )
        .into_response())
}
async fn queue(State(o): State<Office>, h: HeaderMap) -> Reply {
    let actor = o.auth.actor(&h, now())?;
    if !actor.read() {
        return Err(StatusCode::FORBIDDEN);
    }
    let rows=sqlx::query_as::<_,(String,i64,String,i64,String,i64)>("SELECT id,page,body,created,status,revision FROM terra_comments ORDER BY CASE WHEN status='pending' THEN 0 ELSE 1 END,created DESC,id DESC LIMIT 100").fetch_all(&o.pool).await.map_err(unavailable)?;
    let rows:Vec<_>=rows.into_iter().map(|(id,page,body,created,status,version)|json!({"id":id,"page":page,"body":body,"created":created,"status":status,"version":version})).collect();
    Ok((
        [
            ("cache-control", "no-store"),
            (
                "x-terra-can-change",
                if actor.write() { "yes" } else { "no" },
            ),
        ],
        Json(rows),
    )
        .into_response())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    version: i64,
    status: String,
}
async fn moderate(
    State(o): State<Office>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(d): Json<Decision>,
) -> Reply {
    let actor = o.auth.actor(&h, now())?;
    if !actor.write() {
        return Err(StatusCode::FORBIDDEN);
    }
    if !matches!(d.status.as_str(), "published" | "hidden") {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let changed=sqlx::query("UPDATE terra_comments SET status=$1,revision=revision+1 WHERE id=$2 AND revision=$3 AND status<>$1").bind(&d.status).bind(&id).bind(d.version).execute(&mut *tx).await.map_err(unavailable)?;
    if changed.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }
    sqlx::query(
        "INSERT INTO terra_comment_events(id,revision,actor,status,changed) VALUES($1,$2,$3,$4,$5)",
    )
    .bind(id)
    .bind(d.version + 1)
    .bind(&actor.name)
    .bind(d.status)
    .bind(now())
    .execute(&mut *tx)
    .await
    .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
