use super::*;
use sqlx::{SqliteConnection as Db, sqlite::SqliteConnectOptions};
use std::{fs, path::Path};
pub(super) fn checksum(p: &Path) -> Result<String> {
    ensure!(p.is_file() && !p.is_symlink(), "Expected a regular file");
    let mut stream = fs::File::open(p)?;
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = [0; 65536];
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ctx.update(&buf[..n])
    }
    Ok(data_encoding::HEXLOWER.encode(ctx.finish().as_ref()))
}
fn walk(root: &Path, dir: &Path, to: Option<&Path>, out: &mut V) -> Result<()> {
    ensure!(dir.is_dir() && !dir.is_symlink(), "Unsafe directory");
    for item in fs::read_dir(dir)? {
        let path = item?.path();
        ensure!(!path.is_symlink(), "Symlink refused");
        let rel = path.strip_prefix(root)?;
        if let Some(dest) = to {
            let dst = dest.join(rel);
            if path.is_dir() {
                fs::create_dir(&dst)?
            } else {
                ensure!(path.is_file(), "Special file");
                fs::copy(&path, dst)?;
            }
        }
        if path.is_dir() {
            walk(root, &path, to, out)?
        } else {
            out[rel.to_str().context("Non-UTF8 file")?] = json!(checksum(&path)?)
        }
    }
    Ok(())
}
fn tree(p: &Path, to: Option<&Path>) -> Result<V> {
    if let Some(dest) = to {
        project::mkdir(dest)?;
        ensure!(
            !dest.canonicalize()?.starts_with(p.canonicalize()?),
            "Destination inside source"
        )
    }
    let mut files = json!({});
    walk(p, p, to, &mut files)?;
    Ok(files)
}
async fn db(p: &Path, writable: bool) -> Result<Db> {
    use sqlx::Connection;
    ensure!(p.is_file() && !p.is_symlink(), "No SQLite file");
    Ok(Db::connect_with(&SqliteConnectOptions::new().filename(p).read_only(!writable)).await?)
}
async fn check(conn: &mut Db) -> Result<()> {
    use futures_util::TryStreamExt;
    let result = sqlx::query_scalar::<_, String>("PRAGMA integrity_check")
        .fetch_all(&mut *conn)
        .await?;
    ensure!(result == ["ok"], "SQLite integrity failure");
    sqlx::query_scalar::<_, i64>("SELECT version FROM site_commits LIMIT 1")
        .fetch_one(&mut *conn)
        .await?;
    sqlx::query("SELECT resource_id FROM resource_versions LIMIT 1")
        .fetch_one(&mut *conn)
        .await?;
    let tables =
        sqlx::query_scalar::<_, String>("SELECT name FROM sqlite_master WHERE type='table'")
            .fetch_all(&mut *conn)
            .await?;
    if tables.iter().any(|t| t == "media_history") {
        let sql = if tables.iter().any(|t| t == "media_blobs") {
            "SELECT h.checksum,CASE WHEN length(h.bytes)>0 THEN h.bytes ELSE b.bytes END FROM media_history h LEFT JOIN media_blobs b ON b.checksum=h.checksum"
        } else {
            "SELECT checksum,bytes FROM media_history"
        };
        let mut rows = sqlx::query_as::<_, (String, Vec<u8>)>(sql).fetch(&mut *conn);
        while let Some((hash, bytes)) = rows.try_next().await? {
            ensure!(
                !bytes.is_empty() && crate::store::checksum(&bytes) == hash,
                "Media checksum mismatch"
            )
        }
    }
    Ok(())
}
pub(super) async fn verify(p: &Path) -> Result<V> {
    ensure!(!p.is_symlink(), "Invalid bundle");
    let manifest = scan::load(&p.join("manifest.json"))?;
    let data = p.join("data");
    ensure!(
        manifest["format"] == 1
            && manifest["postgres"].is_boolean()
            && tree(&data, None)? == manifest["files"],
        "Checksum mismatch"
    );
    if manifest["postgres"] == true {
        ensure!(
            std::process::Command::new("pg_restore")
                .arg("--file=-")
                .stdin(fs::File::open(data.join("database.dump"))?)
                .stdout(std::process::Stdio::null())
                .status()?
                .success(),
            "pg_restore failed"
        );
    } else {
        check(&mut db(&data.join("storage/terra.sqlite"), false).await?).await?
    }
    Ok(manifest)
}
