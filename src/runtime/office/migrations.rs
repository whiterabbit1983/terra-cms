//! Additive Operator migrations. Versions from shipped binaries are immutable.
//! Only constant SQL is accepted. The caller owns a single transaction through startup.
use super::schema::MIGRATIONS;
use super::*;
fn checksum(steps: &[&str]) -> String {
    crate::core::hash(steps.join("\n").as_bytes())
}
pub(super) async fn apply(db: &mut sqlx::AnyConnection) -> Result<()> {
    // Serialize concurrent starters on both backends before reading the ledger.
    sqlx::query("UPDATE terra_identity SET schema_version=schema_version WHERE singleton=1")
        .execute(&mut *db)
        .await?;
    sqlx::query(super::schema::LEDGER).execute(&mut *db).await?;
    let rows = sqlx::query_as::<_, (i64, String)>(
        "SELECT version,digest FROM terra_migrations ORDER BY version",
    )
    .fetch_all(&mut *db)
    .await?;
    ensure!(
        rows.len() <= MIGRATIONS.len(),
        "Database requires a newer Operator"
    );
    for (i, (version, digest)) in rows.iter().enumerate() {
        ensure!(
            *version == i as i64 + 1 && *digest == checksum(MIGRATIONS[i]),
            "Invalid migration history"
        );
    }
    for (i, steps) in MIGRATIONS.iter().enumerate().skip(rows.len()) {
        for &stmt in *steps {
            sqlx::query(stmt).execute(&mut *db).await?;
        }
        sqlx::query("INSERT INTO terra_migrations(version,digest,applied) VALUES($1,$2,$3)")
            .bind(i as i64 + 1)
            .bind(checksum(steps))
            .bind(now())
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}
