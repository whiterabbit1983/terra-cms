//! Append-only additive migrations. Legacy bootstrap remains separate.
use crate::store::digest;
use sqlx::{AnyPool, Error, Result, query, query_as, query_scalar};

const STEPS: &[(&str, &str)] = &[
    (
        "crop-queue",
        "CREATE TABLE IF NOT EXISTS crop_queue(id BIGINT PRIMARY KEY,revision BIGINT NOT NULL,attempts BIGINT NOT NULL)",
    ),
    (
        "section-data",
        "CREATE TABLE IF NOT EXISTS package_state(name TEXT NOT NULL,pin TEXT NOT NULL,token TEXT NOT NULL,data TEXT NOT NULL,PRIMARY KEY(name,pin))",
    ),
    (
        "file-archives",
        "CREATE TABLE IF NOT EXISTS file_versions(id BIGINT PRIMARY KEY,reference TEXT NOT NULL,path TEXT NOT NULL,actor TEXT NOT NULL,ts BIGINT NOT NULL,source TEXT NOT NULL)",
    ),
    (
        "archive-lookup",
        "CREATE INDEX IF NOT EXISTS file_history_lookup ON file_versions(reference,path,id)",
    ),
    (
        "editorial",
        "CREATE TABLE IF NOT EXISTS editorial(page BIGINT PRIMARY KEY,data TEXT NOT NULL)",
    ),
    (
        "editorial-dates",
        "CREATE TABLE IF NOT EXISTS editorial_dates(page BIGINT PRIMARY KEY,due BIGINT NOT NULL,failed BIGINT NOT NULL)",
    ),
    (
        "media-descriptions",
        "CREATE TABLE IF NOT EXISTS media_descriptions(id BIGINT PRIMARY KEY,alt TEXT NOT NULL)",
    ),
    (
        "manager-notices",
        "CREATE TABLE IF NOT EXISTS manager_notices(id TEXT PRIMARY KEY,recipient TEXT NOT NULL,actor TEXT NOT NULL,ts BIGINT NOT NULL,message TEXT NOT NULL,page BIGINT NOT NULL,seen BIGINT NOT NULL)",
    ),
    (
        "notice-index",
        "CREATE INDEX IF NOT EXISTS notice_owner ON manager_notices(recipient,ts,id)",
    ),
    (
        "manager-tabs",
        "CREATE TABLE IF NOT EXISTS manager_tabs(owner TEXT NOT NULL,position BIGINT NOT NULL,page BIGINT NOT NULL,data TEXT NOT NULL,PRIMARY KEY(owner,position))",
    ),
    (
        "manager-preferences",
        "CREATE TABLE IF NOT EXISTS manager_preferences(owner TEXT NOT NULL,attribute TEXT NOT NULL,choice TEXT NOT NULL,PRIMARY KEY(owner,attribute))",
    ),
    (
        "media-folders",
        "CREATE TABLE IF NOT EXISTS media_folders(path TEXT PRIMARY KEY)",
    ),
    (
        "media-meta",
        "CREATE TABLE IF NOT EXISTS media_meta(id BIGINT PRIMARY KEY,folder TEXT NOT NULL DEFAULT '',tags TEXT NOT NULL DEFAULT '[]',caption TEXT NOT NULL DEFAULT '',credit TEXT NOT NULL DEFAULT '')",
    ),
    (
        "media-info",
        "CREATE TABLE IF NOT EXISTS media_info(id BIGINT PRIMARY KEY,width BIGINT NOT NULL,height BIGINT NOT NULL,optimized BIGINT NOT NULL,checksum TEXT NOT NULL)",
    ),
    (
        "staff-profiles",
        "CREATE TABLE IF NOT EXISTS staff_profiles(owner TEXT PRIMARY KEY,token TEXT NOT NULL,data TEXT NOT NULL)",
    ),
    (
        "staff-groups",
        "CREATE TABLE IF NOT EXISTS staff_groups(path TEXT PRIMARY KEY,data TEXT NOT NULL)",
    ),
    (
        "staff-access",
        "CREATE TABLE IF NOT EXISTS staff_access(owner TEXT PRIMARY KEY,team TEXT NOT NULL,data TEXT NOT NULL)",
    ),
    (
        "staff-cover",
        "CREATE TABLE IF NOT EXISTS staff_cover(owner TEXT PRIMARY KEY,substitute TEXT NOT NULL,until_at BIGINT NOT NULL)",
    ),
    (
        "grid-jobs",
        "CREATE TABLE IF NOT EXISTS grid_jobs(id TEXT PRIMARY KEY, actor TEXT NOT NULL, login TEXT NOT NULL, created BIGINT NOT NULL, state TEXT NOT NULL, payload TEXT NOT NULL, revision BIGINT NOT NULL)",
    ),
    (
        "visitor-profile",
        "CREATE TABLE IF NOT EXISTS visitor_profile(owner TEXT PRIMARY KEY,token TEXT NOT NULL,data TEXT NOT NULL)",
    ),
    (
        "signup-data",
        "CREATE TABLE IF NOT EXISTS signup_data(id TEXT PRIMARY KEY,data TEXT NOT NULL)",
    ),
    (
        "signup-mode",
        "CREATE TABLE IF NOT EXISTS signup_mode(id BIGINT PRIMARY KEY)",
    ),
    (
        "document-bodies",
        "CREATE TABLE IF NOT EXISTS document_bodies(hash TEXT PRIMARY KEY, source TEXT NOT NULL)",
    ),
    (
        "search-checkpoint",
        "CREATE TABLE IF NOT EXISTS search_checkpoint(slot BIGINT PRIMARY KEY,revision BIGINT NOT NULL,checksum TEXT NOT NULL,payload TEXT NOT NULL)",
    ),
    (
        "media-history",
        "CREATE TABLE IF NOT EXISTS media_history(id BIGINT NOT NULL,revision BIGINT NOT NULL,actor TEXT NOT NULL,created BIGINT NOT NULL,mime TEXT NOT NULL,checksum TEXT NOT NULL,bytes BYTEA NOT NULL,PRIMARY KEY(id,revision))",
    ),
    (
        "media-blobs",
        "CREATE TABLE IF NOT EXISTS media_blobs(checksum TEXT PRIMARY KEY,bytes BYTEA NOT NULL)",
    ),
    (
        "archive-digest-index",
        "CREATE INDEX IF NOT EXISTS media_history_checksum ON media_history(checksum)",
    ),
    (
        "tree-parents",
        "CREATE TABLE IF NOT EXISTS tree_parents(id BIGINT PRIMARY KEY,parent BIGINT NOT NULL)",
    ),
    (
        "tree-children",
        "CREATE INDEX IF NOT EXISTS tree_children ON tree_parents(parent,id)",
    ),
    (
        "agent-expiry",
        "CREATE TABLE IF NOT EXISTS agent_expiry(owner TEXT PRIMARY KEY, expires BIGINT NOT NULL)",
    ),
];

pub async fn migrate(pool: &AnyPool, sqlite: bool, mode: &str) -> Result<Vec<&'static str>> {
    if !matches!(mode, "plan" | "check" | "apply") {
        return Err(Error::Protocol(
            "Expected schema plan, check or apply".into(),
        ));
    }
    let mut tx = pool.begin().await?;
    let exists:i64=query_scalar(if sqlite{
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='terra_schema'"
    }else{
        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=current_schema() AND table_name='terra_schema'"
    }).fetch_one(&mut *tx).await?;
    let rows = if exists == 0 {
        Vec::new()
    } else {
        query_as::<_, (i64, String, String)>(
            "SELECT step,name,checksum FROM terra_schema ORDER BY step",
        )
        .fetch_all(&mut *tx)
        .await?
    };
    for (i, (step, name, hash)) in rows.iter().enumerate() {
        if *step != i as i64 + 1
            || !STEPS
                .get(i)
                .is_some_and(|(key, sql)| key == name && digest(sql) == *hash)
        {
            return Err(Error::Protocol(
                "Unexpected or modified migration history; check the release and database".into(),
            ));
        }
    }
    let pending: Vec<_> = STEPS[rows.len()..].iter().map(|(name, _)| *name).collect();
    if mode == "check" && !pending.is_empty() {
        return Err(Error::Protocol(
            "Pending migrations; run schema plan and schema apply offline".into(),
        ));
    }
    if mode == "apply" && !pending.is_empty() {
        query("CREATE TABLE IF NOT EXISTS terra_schema(step BIGINT PRIMARY KEY,name TEXT NOT NULL,checksum TEXT NOT NULL,applied TEXT NOT NULL)").execute(&mut *tx).await?;
        for (i, (name, sql)) in STEPS.iter().enumerate().skip(rows.len()) {
            query(*sql).execute(&mut *tx).await?;
            query("INSERT INTO terra_schema(step,name,checksum,applied) VALUES($1,$2,$3,CAST(CURRENT_TIMESTAMP AS TEXT))").bind(i as i64+1).bind(*name).bind(digest(sql)).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    Ok(pending)
}

pub async fn command(url: &str, mode: &str) -> Result<()> {
    sqlx::any::install_default_drivers();
    let pool = sqlx::any::AnyPoolOptions::new()
        .max_connections(1)
        .connect(url)
        .await?;
    let steps = migrate(&pool, url.starts_with("sqlite:"), mode).await?;
    println!("{}", serde_json::json!({"mode":mode,"steps":steps}));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn ledger_checks_drift_and_rolls_back() {
        sqlx::any::install_default_drivers();
        let db = sqlx::any::AnyPoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        query("CREATE TABLE file_versions(id BIGINT)")
            .execute(&db)
            .await
            .unwrap();
        assert!(migrate(&db, true, "apply").await.is_err());
        assert_eq!(migrate(&db, true, "plan").await.unwrap().len(), STEPS.len());
        query("DROP TABLE file_versions")
            .execute(&db)
            .await
            .unwrap();
        migrate(&db, true, "apply").await.unwrap();
        assert!(migrate(&db, true, "check").await.is_ok());
        query("UPDATE terra_schema SET checksum='changed' WHERE step=1")
            .execute(&db)
            .await
            .unwrap();
        assert!(migrate(&db, true, "apply").await.is_err());
    }
}
