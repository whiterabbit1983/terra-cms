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
pub(super) async fn db(p: &Path, writable: bool) -> Result<Db> {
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
use std::{path::PathBuf, process::Command};
pub(super) fn stage(dest: &Path) -> Result<tempfile::TempDir> {
    ensure!(
        !dest.try_exists()? && !dest.is_symlink(),
        "Destination exists"
    );
    Ok(tempfile::tempdir_in(
        dest.parent().context("Missing parent")?,
    )?)
}
pub(super) fn publish(stage: tempfile::TempDir, dest: &Path) -> Result<()> {
    // Reserve the name on Unix. Windows rejects rename onto an existing directory.
    #[cfg(unix)]
    fs::create_dir(dest)?;
    if let Err(e) = fs::rename(stage.path(), dest) {
        #[cfg(unix)]
        fs::remove_dir(dest)?;
        return Err(e.into());
    }
    Ok(())
}
fn pg_database() -> Result<String> {
    let name = env::var("PGDATABASE")?;
    ensure!(
        (1..=63).contains(&name.len())
            && !name.as_bytes()[0].is_ascii_digit()
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
        "Set PGDATABASE to a simple database name"
    );
    Ok(name)
}
pub(super) async fn create(a: &V) -> Result<V> {
    let dest = std::path::absolute(string(a, "destination")?)?;
    let stage = stage(&dest)?;
    let data = stage.path().join("data");
    project::mkdir(&data.join("storage"))?;
    let mut roots = vec![("storage/public".to_owned(), PathBuf::from("storage/public"))];
    for (key, var, default) in [
        ("storage/elements", "TERRA_ELEMENT_ROOT", "storage/elements"),
        ("sources/external", "TERRA_MEDIA_MOUNT", ""),
        ("catalog", "TERRA_PACKAGE_CATALOG", ""),
    ] {
        if let Ok(path) = env::var(var) {
            if !path.is_empty() {
                roots.push((key.into(), path.into()))
            }
        } else if !default.is_empty() && Path::new(default).exists() {
            roots.push((key.into(), default.into()))
        }
    }
    let sources: V =
        serde_json::from_str(&env::var("TERRA_FILE_SOURCES").unwrap_or_else(|_| "{}".into()))?;
    for (name, cfg) in sources.as_object().context("Invalid source map")? {
        ensure!(
            !matches!(name.as_str(), "" | "local" | "external")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)),
            "Invalid source ID"
        );
        let path = if cfg["s3"].is_null() {
            string(cfg, "path")?
        } else {
            string(&a["mirrors"], name).context("Supply a local mirror of each remote source")?
        };
        roots.push((format!("sources/{name}"), path.into()));
    }
    for (key, p) in roots {
        tree(&p, Some(&data.join(key)))?;
    }
    let pg = a["postgres"] == true;
    if pg {
        pg_database()?;
        ensure!(
            Command::new("pg_dump")
                .args([
                    "-Fc",
                    "--exclude-table-data=public.active_logins",
                    "--exclude-table-data=public.mail_codes"
                ])
                .stdout(fs::File::create_new(data.join("database.dump"))?)
                .status()?
                .success(),
            "pg_dump failed"
        );
    } else {
        let url = env::var("TERRA_DATABASE_URL").unwrap_or_default();
        ensure!(
            !url.starts_with("postgres")
                && (url.is_empty()
                    || url == "sqlite://storage/terra.sqlite?mode=rwc"
                    || a["sqlite"].is_string()),
            "Select PostgreSQL or supply explicit SQLite path"
        );
        let path = data.join("storage/terra.sqlite");
        let mut src = db(
            Path::new(a["sqlite"].as_str().unwrap_or("storage/terra.sqlite")),
            false,
        )
        .await?;
        sqlx::query("VACUUM INTO ?")
            .bind(path.to_str().context("Path")?)
            .execute(&mut src)
            .await?;
        let mut conn = db(&path, true).await?;
        check(&mut conn).await?;
        sqlx::query("DELETE FROM active_logins")
            .execute(&mut conn)
            .await?;
        sqlx::query("DELETE FROM mail_codes")
            .execute(&mut conn)
            .await?;
        sqlx::query("VACUUM").execute(&mut conn).await?;
        sqlx::Connection::close(conn).await?;
    }
    let manifest = json!({"format":1,"postgres":pg,"files":tree(&data,None)?});
    project::write(
        &stage.path().join("manifest.json"),
        &project::dump(&manifest),
    )?;
    verify(stage.path()).await?;
    publish(stage, &dest)?;
    Ok(json!({"destination":dest,"postgres":pg}))
}
pub(super) async fn restore(p: &Path, dest: &Path, trial: bool) -> Result<V> {
    let manifest = verify(p).await?;
    let stage = stage(dest)?;
    ensure!(
        !stage.path().canonicalize()?.starts_with(p.canonicalize()?),
        "Destination inside bundle"
    );
    tree(&p.join("data"), Some(stage.path()))?;
    ensure!(
        tree(stage.path(), None)? == manifest["files"],
        "Restore mismatch"
    );
    if manifest["postgres"] == true {
        ensure!(!trial, "Use a separate PostgreSQL database");
        let name = pg_database()?;
        ensure!(
            Command::new("createdb")
                .args(["--template=template0", &name])
                .status()?
                .success(),
            "New database required"
        );
        let file = stage.path().join("database.dump");
        ensure!(
            Command::new("pg_restore")
                .args([
                    "--single-transaction",
                    "--no-owner",
                    "--no-privileges",
                    "--dbname",
                    &name
                ])
                .stdin(fs::File::open(&file)?)
                .status()?
                .success(),
            "Restore failed; inspect the new database"
        );
        fs::remove_file(file)?;
    }
    publish(stage, dest)?;
    Ok(json!({"destination":dest}))
}
async fn revisions(conn: &mut Db) -> Result<usize> {
    let rows = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT version,metadata,page_order FROM site_commits",
    )
    .fetch_all(&mut *conn)
    .await?;
    for (ver, meta, order) in &rows {
        let ids: Vec<i64> = serde_json::from_str(order)?;
        let mut seen: std::collections::BTreeSet<i64> = ids.iter().copied().collect();
        ensure!(
            seen.len() == ids.len()
                && seen.contains(&1)
                && serde_json::from_str::<V>(meta)?.is_object(),
            "Invalid revision"
        );
        let pages=sqlx::query_as::<_,(i64,String)>("SELECT r.resource_id,r.data FROM resource_versions r JOIN (SELECT resource_id,MAX(version) v FROM resource_versions WHERE version<=? GROUP BY resource_id) last ON last.resource_id=r.resource_id AND last.v=r.version WHERE r.data<>''").bind(*ver).fetch_all(&mut *conn).await?;
        for (id, raw) in pages {
            let page: V = serde_json::from_str(&raw)?;
            ensure!(seen.remove(&id) && page["id"] == id, "Invalid resource");
            if let Some(hash) = page["body_hash"].as_str() {
                let body = sqlx::query_scalar::<_, String>(
                    "SELECT source FROM document_bodies WHERE hash=?",
                )
                .bind(hash)
                .fetch_one(&mut *conn)
                .await?;
                ensure!(
                    page["content"] == "" && crate::store::digest(&body) == hash,
                    "Invalid body"
                );
            }
        }
        ensure!(seen.is_empty(), "Missing resources at {ver}");
    }
    Ok(rows.len())
}
pub(super) async fn rehearse(a: &V) -> Result<V> {
    let scratch = tempfile::tempdir_in(string(a, "scratch")?)?;
    let dest = scratch.path().join("trial");
    restore(Path::new(string(a, "bundle")?), &dest, true).await?;
    let path = dest.join("storage/terra.sqlite");
    let before = path.metadata()?.len();
    let mut conn = db(&path, true).await?;
    let sessions = sqlx::query_scalar::<_, i64>(
        "SELECT (SELECT COUNT(*) FROM active_logins)+(SELECT COUNT(*) FROM mail_codes)",
    )
    .fetch_one(&mut conn)
    .await?;
    ensure!(sessions == 0, "Transient sessions found");
    let count = revisions(&mut conn).await?;
    sqlx::query("REINDEX").execute(&mut conn).await?;
    sqlx::query("ANALYZE").execute(&mut conn).await?;
    sqlx::query("VACUUM").execute(&mut conn).await?;
    check(&mut conn).await?;
    ensure!(revisions(&mut conn).await? == count, "Commit count changed");
    sqlx::Connection::close(conn).await?;
    Ok(json!({"commits":count,"original_bytes":before,"maintained_bytes":path.metadata()?.len()}))
}
pub(super) async fn scheduled(mut a: V) -> Result<V> {
    let root = Path::new(string(&a, "destination")?).canonicalize()?;
    ensure!(
        root.is_dir()
            && !Path::new(string(&a, "destination")?).is_symlink()
            && !root.starts_with(Path::new("storage").canonicalize()?),
        "Use external storage"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            root.metadata()?.permissions().mode() & 0o077 == 0,
            "Private directory required"
        )
    }
    let lock = Path::new("storage/.backup.lock");
    ensure!(!lock.is_symlink(), "Unexpected link");
    let lock = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(lock)?;
    lock.try_lock()?;
    let hours = a["hours"]
        .as_u64()
        .filter(|h| (1..=8760).contains(h))
        .context("Interval 1..8760")?;
    let bucket = crate::site::now() / (hours * 3600);
    let dest = root.join(format!("terra-{hours}h-{bucket:010}"));
    if dest.try_exists()? {
        verify(&dest).await?;
        return Ok(json!({"verified":dest}));
    }
    a["destination"] = json!(dest);
    create(&a).await
}
