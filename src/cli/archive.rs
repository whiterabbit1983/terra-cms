use super::*;
use futures_util::TryStreamExt;
use sqlx::{Connection, query, query_as, query_scalar};
pub(super) async fn run(a: &V) -> Result<V> {
    let mut db = backup::db(std::path::Path::new(string(a, "database")?), true).await?;
    let mut tx = db.begin_with("BEGIN EXCLUSIVE").await?;
    query("CREATE TEMP TABLE refs(hash TEXT PRIMARY KEY NOT NULL)")
        .execute(&mut *tx)
        .await?;
    let mut hashes = std::collections::BTreeSet::new();
    {
        let mut rows =
            query_scalar::<_, String>("SELECT data FROM resource_versions WHERE data<>''")
                .fetch(&mut *tx);
        while let Some(raw) = rows.try_next().await? {
            let page: V = serde_json::from_str(&raw)?;
            if let Some(h) = page.get("body_hash") {
                hashes.insert(h.as_str().context("Malformed body reference")?.to_owned());
            }
        }
    }
    for h in hashes {
        query("INSERT INTO refs VALUES(?)")
            .bind(h)
            .execute(&mut *tx)
            .await?;
    }
    ensure!(
        query("SELECT hash FROM refs EXCEPT SELECT hash FROM document_bodies LIMIT 1")
            .fetch_optional(&mut *tx)
            .await?
            .is_none(),
        "Missing historical document"
    );
    {
        let mut rows = query_as::<_, (String, String)>("SELECT hash,source FROM document_bodies")
            .fetch(&mut *tx);
        while let Some((hash, text)) = rows.try_next().await? {
            ensure!(
                crate::store::digest(&text) == hash,
                "Document checksum mismatch"
            )
        }
    }
    {
        let mut rows=query_as::<_,(String,Vec<u8>)>("SELECT h.checksum,CASE WHEN length(h.bytes)>0 THEN h.bytes ELSE b.bytes END FROM media_history h LEFT JOIN media_blobs b ON b.checksum=h.checksum UNION ALL SELECT checksum,bytes FROM media_blobs UNION ALL SELECT i.checksum,m.bytes FROM media_info i JOIN media m ON m.id=i.id WHERE i.checksum<>''").fetch(&mut *tx);
        while let Some((hash, data)) = rows.try_next().await? {
            ensure!(
                !data.is_empty() && crate::store::checksum(&data) == hash,
                "Image checksum mismatch"
            )
        }
    }
    let keys = query_scalar::<_, String>(
        "SELECT hash FROM document_bodies EXCEPT SELECT hash FROM refs ORDER BY hash LIMIT 100",
    )
    .fetch_all(&mut *tx)
    .await?;
    let token = crate::store::digest(&serde_json::to_string(&keys)?.replace("\",\"", "\", \""));
    let mut deleted = 0;
    if let Some(approval) = a["approval"].as_str() {
        ensure!(
            !keys.is_empty() && approval == token,
            "Changed or empty selection"
        );
        for k in &keys {
            deleted += query("DELETE FROM document_bodies WHERE hash=?")
                .bind(k)
                .execute(&mut *tx)
                .await?
                .rows_affected()
        }
    }
    tx.commit().await?;
    Ok(json!({"approval":token,"candidates":keys.len(),"deleted":deleted}))
}
