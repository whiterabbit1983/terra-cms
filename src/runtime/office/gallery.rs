//! Explicit public submissions. Private files are never a source for this API.
use super::*;
use crate::core::hash;
use axum::body::Bytes;
use data_encoding::{BASE64, HEXLOWER};
const MAX: usize = 262144;

pub(super) fn routes() -> Router<Office> {
    Router::new()
        .route("/api/member/gallery", get(mine).post(submit))
        .route("/api/member/gallery/{id}", axum::routing::delete(withdraw))
        .route("/api/gallery", get(feed))
        .route("/api/gallery/{id}", get(published))
        .route("/office/gallery", get(queue))
        .route("/office/gallery/{id}", get(preview).post(decide))
        .layer(DefaultBodyLimit::max(MAX))
}

// Decode pixels and create a fresh still PNG without names, profiles or text chunks.
fn normalize(input: Bytes) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(input),
        png::Limits {
            bytes: 4 * 1024 * 1024,
        },
    );
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.width > 512 || info.height > 512 || info.animation_control.is_some() {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()?.min(512 * 512 * 4)];
    let frame = reader.next_frame(&mut buf).ok()?;
    reader.finish().ok()?;
    let mut raw = Vec::new();
    let mut encoder = png::Encoder::new(&mut raw, frame.width, frame.height);
    encoder.set_color(frame.color_type);
    encoder.set_depth(frame.bit_depth);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&buf[..frame.buffer_size()]).ok()?;
    writer.finish().ok()?;
    (raw.len() <= MAX).then_some(raw)
}
fn data(value: serde_json::Value) -> Response {
    ([("cache-control", "private, no-store")], Json(value)).into_response()
}
async fn submit(State(o): State<Office>, h: HeaderMap, input: Bytes) -> Reply {
    static JOBS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    members::same_origin(&h)?;
    let user = members::current(&o, &h)
        .await?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    if h.get("content-type").is_none_or(|v| v != "image/png") {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let permit = JOBS
        .try_acquire()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    let raw = tokio::task::spawn_blocking(move || {
        let _guard = permit;
        normalize(input)
    })
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    .ok_or(StatusCode::UNPROCESSABLE_ENTITY)?;
    let id = HEXLOWER.encode(&rand::random::<[u8; 16]>());
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let locked =
        sqlx::query("UPDATE terra_members SET disabled=disabled WHERE id=$1 AND disabled=0")
            .bind(&user)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
    if locked.rows_affected() != 1 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM terra_gallery WHERE member=$1")
        .bind(&user)
        .fetch_one(&mut *tx)
        .await
        .map_err(unavailable)?;
    if count >= 8 {
        return Err(StatusCode::INSUFFICIENT_STORAGE);
    }
    sqlx::query("INSERT INTO terra_gallery(id,member,created,status,revision,checksum,payload) VALUES($1,$2,$3,'pending',1,$4,$5)").bind(&id).bind(&user).bind(now()).bind(hash(&raw)).bind(BASE64.encode(&raw)).execute(&mut *tx).await.map_err(unavailable)?;
    log(&mut tx, &id, 1, "pending", &format!("member:{user}")).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok((
        StatusCode::CREATED,
        data(json!({"id":id,"version":1,"status":"pending"})),
    )
        .into_response())
}
async fn log(
    db: &mut sqlx::AnyConnection,
    id: &str,
    version: i64,
    status: &str,
    actor: &str,
) -> Result<(), StatusCode> {
    sqlx::query(
        "INSERT INTO terra_gallery_events(id,revision,status,actor,changed) VALUES($1,$2,$3,$4,$5)",
    )
    .bind(id)
    .bind(version)
    .bind(status)
    .bind(actor)
    .bind(now())
    .execute(db)
    .await
    .map_err(unavailable)?;
    Ok(())
}
async fn feed(State(o): State<Office>) -> Reply {
    let ids=sqlx::query_scalar::<_,String>("SELECT id FROM terra_gallery WHERE status='published' AND EXISTS (SELECT 1 FROM terra_members m WHERE m.id=terra_gallery.member AND m.disabled=0) ORDER BY created DESC,id DESC LIMIT 100").fetch_all(&o.pool).await.map_err(unavailable)?;
    Ok(data(json!(ids)))
}
fn entries(rows: Vec<(String, String, i64)>) -> Response {
    data(serde_json::Value::Array(
        rows.into_iter()
            .map(|(id, status, version)| json!({"id":id,"status":status,"version":version}))
            .collect(),
    ))
}
async fn mine(State(o): State<Office>, h: HeaderMap) -> Reply {
    let user = members::current(&o, &h)
        .await?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let rows = sqlx::query_as(
        "SELECT id,status,revision FROM terra_gallery WHERE member=$1 ORDER BY created DESC,id",
    )
    .bind(user)
    .fetch_all(&o.pool)
    .await
    .map_err(unavailable)?;
    Ok(entries(rows))
}
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Page {
    after: String,
}
async fn queue(
    State(o): State<Office>,
    h: HeaderMap,
    axum::extract::Query(page): axum::extract::Query<Page>,
) -> Reply {
    if !o.auth.actor(&h, now())?.write() {
        return Err(StatusCode::FORBIDDEN);
    }
    if !page.after.is_empty()
        && (page.after.len() != 32 || HEXLOWER.decode(page.after.as_bytes()).is_err())
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut rows=sqlx::query_as::<_,(String,String,i64)>("SELECT id,status,revision FROM terra_gallery WHERE status!='hidden' AND id>$1 ORDER BY id LIMIT 101").bind(page.after).fetch_all(&o.pool).await.map_err(unavailable)?;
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
    let mut response = entries(rows);
    if let Some(next) = next {
        response.headers_mut().insert("x-terra-after", next);
    }
    Ok(response)
}
async fn preview(State(o): State<Office>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    if !o.auth.actor(&h, now())?.write() {
        return Err(StatusCode::FORBIDDEN);
    }
    image(&o, id, true).await
}
async fn published(State(o): State<Office>, Path(id): Path<String>) -> Reply {
    image(&o, id, false).await
}
async fn image(o: &Office, id: String, moderator: bool) -> Reply {
    let (payload, digest) = sqlx::query_as::<_, (String, String)>(
        "SELECT payload,checksum FROM terra_gallery WHERE id=$1 AND ((status='published' AND EXISTS (SELECT 1 FROM terra_members m WHERE m.id=terra_gallery.member AND m.disabled=0)) OR $2=1)",
    )
    .bind(id)
    .bind(i64::from(moderator))
    .fetch_optional(&o.pool)
    .await
    .map_err(unavailable)?
    .ok_or(StatusCode::NOT_FOUND)?;
    let raw = BASE64
        .decode(payload.as_bytes())
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if hash(&raw) != digest {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    Ok((
        [
            ("content-type", "image/png"),
            ("cache-control", "private, no-store"),
            ("x-content-type-options", "nosniff"),
            ("cross-origin-resource-policy", "same-origin"),
            ("content-security-policy", "sandbox; default-src 'none'"),
        ],
        raw,
    )
        .into_response())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    version: i64,
    status: String,
}
async fn decide(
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
    let row=sqlx::query("UPDATE terra_gallery SET status=$1,revision=revision+1 WHERE id=$2 AND revision=$3 AND (status='pending' OR (status='published' AND $1='hidden'))").bind(&d.status).bind(&id).bind(d.version).execute(&mut *tx).await.map_err(unavailable)?;
    if row.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }
    log(&mut tx, &id, d.version + 1, &d.status, &actor.name).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
async fn withdraw(State(o): State<Office>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    members::same_origin(&h)?;
    let user = members::current(&o, &h)
        .await?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let rev = sqlx::query_scalar::<_, i64>(
        "DELETE FROM terra_gallery WHERE id=$1 AND member=$2 RETURNING revision",
    )
    .bind(&id)
    .bind(&user)
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable)?
    .ok_or(StatusCode::NOT_FOUND)?;
    log(
        &mut tx,
        &id,
        rev + 1,
        "withdrawn",
        &format!("member:{user}"),
    )
    .await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
