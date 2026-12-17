//! Private, opaque bytes; never map a name to a path or serve inline content.
use super::*;
use crate::core::hash;
use axum::body::Bytes;
use data_encoding::BASE64;
pub(super) fn routes() -> Router<Office> {
    Router::new()
        .route("/api/member/files", get(list).post(upload))
        .route("/api/member/files/{id}", get(download).delete(remove))
        .layer(DefaultBodyLimit::max(262144))
}
async fn owner(o: &Office, h: &HeaderMap) -> Result<String, StatusCode> {
    members::same_origin(h)?;
    members::current(o, h)
        .await?
        .ok_or(StatusCode::UNAUTHORIZED)
}
async fn upload(State(o): State<Office>, h: HeaderMap, bytes: Bytes) -> Reply {
    let user = owner(&o, &h).await?;
    let name = h
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::BAD_REQUEST)?;
    if bytes.is_empty()
        || name.is_empty()
        || name.len() > 100
        || name.starts_with('.')
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let id = data_encoding::HEXLOWER.encode(&rand::random::<[u8; 16]>());
    let digest = hash(&bytes);
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    sqlx::query("INSERT INTO terra_upload_limits(member,bytes_used,files_used) VALUES($1,0,0) ON CONFLICT(member) DO NOTHING").bind(&user).execute(&mut *tx).await.map_err(unavailable)?;
    let result=sqlx::query("UPDATE terra_upload_limits SET bytes_used=bytes_used+$1,files_used=files_used+1 WHERE member=$2 AND bytes_used+$1<=2097152 AND files_used<32").bind(bytes.len()as i64).bind(&user).execute(&mut *tx).await.map_err(unavailable)?;
    if result.rows_affected() != 1 {
        return Err(StatusCode::INSUFFICIENT_STORAGE);
    }
    sqlx::query("INSERT INTO terra_private_files(id,member,created,name,size_bytes,checksum,payload) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(&id).bind(user).bind(now()).bind(name).bind(bytes.len()as i64).bind(&digest).bind(BASE64.encode(&bytes)).execute(&mut *tx).await.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok((StatusCode::CREATED, Json(json!({"id":id,"sha256":digest}))).into_response())
}
async fn list(State(o): State<Office>, h: HeaderMap) -> Reply {
    let user = owner(&o, &h).await?;
    let rows=sqlx::query_as::<_,(String,String,i64,String)>("SELECT id,name,size_bytes,checksum FROM terra_private_files WHERE member=$1 ORDER BY created DESC,id DESC LIMIT 32").bind(user).fetch_all(&o.pool).await.map_err(unavailable)?;
    let files: Vec<_> = rows
        .into_iter()
        .map(|(id, name, size, sha256)| json!({"id":id,"name":name,"size":size,"sha256":sha256}))
        .collect();
    Ok(([("cache-control", "private, no-store")], Json(files)).into_response())
}
async fn download(State(o): State<Office>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    let user = owner(&o, &h).await?;
    let (data, digest) = sqlx::query_as::<_, (String, String)>(
        "SELECT payload,checksum FROM terra_private_files WHERE id=$1 AND member=$2",
    )
    .bind(id)
    .bind(user)
    .fetch_optional(&o.pool)
    .await
    .map_err(unavailable)?
    .ok_or(StatusCode::NOT_FOUND)?;
    let raw = BASE64
        .decode(data.as_bytes())
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if hash(&raw) != digest {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    Ok((
        [
            ("content-type", "application/octet-stream"),
            ("content-disposition", "attachment; filename=download.bin"),
            ("x-content-type-options", "nosniff"),
            ("cache-control", "private, no-store"),
            ("content-security-policy", "sandbox; default-src 'none'"),
        ],
        raw,
    )
        .into_response())
}
async fn remove(State(o): State<Office>, h: HeaderMap, Path(id): Path<String>) -> Reply {
    let user = owner(&o, &h).await?;
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let bytes = sqlx::query_scalar::<_, i64>(
        "DELETE FROM terra_private_files WHERE id=$1 AND member=$2 RETURNING size_bytes",
    )
    .bind(id)
    .bind(&user)
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable)?
    .ok_or(StatusCode::NOT_FOUND)?;
    let result=sqlx::query("UPDATE terra_upload_limits SET bytes_used=bytes_used-$1,files_used=files_used-1 WHERE member=$2").bind(bytes).bind(user).execute(&mut *tx).await.map_err(unavailable)?;
    if result.rows_affected() != 1 {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
