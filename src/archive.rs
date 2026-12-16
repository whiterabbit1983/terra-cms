//! Offline PostgreSQL archive checks. Stop all nodes and back up first.
use crate::store::{checksum, digest};
use futures_util::TryStreamExt;
use sqlx::{Error, Result, query, query_as, query_scalar};

pub async fn check(url: &str, approval: Option<&String>) -> Result<serde_json::Value> {
    sqlx::any::install_default_drivers();
    let pool = sqlx::any::AnyPoolOptions::new()
        .max_connections(1)
        .connect(url)
        .await?;
    crate::schema::migrate(&pool, false, "check").await?;
    let mut tx = pool.begin().await?;
    query("LOCK TABLE resource_versions,document_bodies,media,media_info,media_history,media_blobs IN SHARE ROW EXCLUSIVE MODE NOWAIT").execute(&mut *tx).await?;
    query("CREATE TEMP TABLE refs ON COMMIT DROP AS SELECT DISTINCT data::json->>'body_hash' AS hash FROM resource_versions WHERE data<>''").execute(&mut *tx).await?;
    if query_scalar::<_,i64>("SELECT 1::bigint FROM refs r WHERE r.hash IS NOT NULL AND NOT EXISTS(SELECT 1 FROM document_bodies d WHERE d.hash=r.hash) LIMIT 1").fetch_optional(&mut *tx).await?.is_some(){return Err(Error::Protocol("Missing document".into()))}
    {
        let mut rows = query_as::<_, (String, String)>("SELECT hash,source FROM document_bodies")
            .fetch(&mut *tx);
        while let Some((key, data)) = rows.try_next().await? {
            if digest(&data) != key {
                return Err(Error::Protocol("Document checksum".into()));
            }
        }
    }
    {
        let mut rows=query_as::<_,(String,Vec<u8>)>("SELECT checksum,bytes FROM media_blobs UNION ALL SELECT h.checksum,CASE WHEN length(h.bytes)>0 THEN h.bytes ELSE COALESCE(b.bytes,h.bytes) END FROM media_history h LEFT JOIN media_blobs b ON b.checksum=h.checksum UNION ALL SELECT i.checksum,m.bytes FROM media_info i JOIN media m ON m.id=i.id WHERE i.checksum<>''").fetch(&mut *tx);
        while let Some((key, data)) = rows.try_next().await? {
            if data.is_empty() || checksum(&data) != key {
                return Err(Error::Protocol("Image checksum".into()));
            }
        }
    }
    let keys=query_as::<_,(String,String)>("SELECT 'document'::text AS kind,hash FROM document_bodies d WHERE NOT EXISTS(SELECT 1 FROM refs r WHERE r.hash=d.hash) UNION ALL SELECT 'image'::text,checksum FROM media_blobs b WHERE NOT EXISTS(SELECT 1 FROM media_history h WHERE h.checksum=b.checksum) ORDER BY 1,2 LIMIT 100").fetch_all(&mut *tx).await?;
    let token = digest(&serde_json::to_string(&("pg-archive-v1", &keys)).unwrap());
    if let Some(value) = approval {
        if keys.is_empty() || value != &token {
            return Err(Error::Protocol("Empty or changed selection".into()));
        }
        for (kind, key) in &keys {
            let sql = if kind == "document" {
                "DELETE FROM document_bodies WHERE hash=$1"
            } else {
                "DELETE FROM media_blobs WHERE checksum=$1"
            };
            query(sql).bind(key).execute(&mut *tx).await?;
        }
        crate::audit::record(
            &mut tx,
            "system.archive",
            "archive.collect",
            &keys.len().to_string(),
            0,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(
        serde_json::json!({"candidates":keys.len(),"approval":token,"deleted":if approval.is_some(){keys.len()}else{0}}),
    )
}
