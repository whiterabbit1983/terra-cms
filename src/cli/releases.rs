//! Offline deployer. Never run this as the public server's OS user.
use super::*;
#[cfg(any(target_os = "linux", test))]
mod models;
#[cfg(target_os = "linux")]
pub(super) mod scheduled;

// Only identical ledgers guarantee that both runtimes can open the same migrated DB.
#[cfg(any(target_os = "linux", test))]
fn transition(current: Option<&[String]>, next: &[String]) -> (&'static str, bool, bool) {
    match current {
        None => ("initial", true, false),
        Some(old) if old.is_empty() || next.is_empty() => ("unknown", true, false),
        Some(old) if old == next => ("same", true, true),
        Some(old) if next.starts_with(old) => ("upgrade", true, false),
        Some(_) => ("incompatible", false, false),
    }
}
#[cfg(test)]
#[test]
fn operator_schema_transitions() {
    let a = ["base".into(), "first".into()];
    assert_eq!(transition(None, &a), ("initial", true, false));
    assert_eq!(transition(Some(&a), &a), ("same", true, true));
    assert_eq!(transition(Some(&a[..1]), &a), ("upgrade", true, false));
    assert_eq!(
        transition(Some(&a), &a[..1]),
        ("incompatible", false, false)
    );
    assert_eq!(
        transition(Some(&a), &["other".into()]),
        ("incompatible", false, false)
    );
    assert_eq!(transition(Some(&[]), &a), ("unknown", true, false));
}
pub(super) async fn snapshot(opts: &Options, a: &V, restore: bool) -> Result<V> {
    ensure!(
        opts.confirm && opts.remote.is_none() && a["stopped"] == true,
        "Confirm offline state operation"
    );
    transfer(a, restore).await
}

async fn transfer(a: &V, restore: bool) -> Result<V> {
    use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
    use std::path::Path;
    if string(a, if restore { "output" } else { "database" })?.starts_with("postgres:") {
        return pg_state::run(a, restore).await;
    }
    let db = Path::new(string(a, "database")?);
    let target = Path::new(string(a, "output")?);
    ensure!(
        db.is_file() && !db.is_symlink() && !target.try_exists()? && !target.is_symlink(),
        "Expected a database file and new backup path"
    );
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut name = target.as_os_str().to_os_string();
        name.push(suffix);
        let sidecar = Path::new(&name);
        ensure!(
            !sidecar.is_symlink() && !sidecar.try_exists()?,
            "Stale SQLite sidecar at destination"
        );
    }
    let tmp = tempfile::Builder::new()
        .prefix(".snapshot")
        .tempdir_in(target.parent().unwrap())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(tmp.path(), std::fs::Permissions::from_mode(0o700))?;
    }
    let copy = tmp.path().join("state.sqlite");
    if restore {
        std::fs::copy(db, &copy)?;
        ensure!(
            backup::checksum(&copy)? == a["sha256"],
            "Snapshot checksum mismatch"
        );
    } else {
        let mut conn = SqliteConnection::connect_with(
            &SqliteConnectOptions::new().filename(db).read_only(true),
        )
        .await?;
        sqlx::query("VACUUM INTO ?")
            .bind(copy.to_str().context("Backup path")?)
            .execute(&mut conn)
            .await?;
        conn.close().await?;
    }
    let mut conn = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(&copy)
            .read_only(restore),
    )
    .await?;
    sqlx::query("PRAGMA trusted_schema=OFF")
        .execute(&mut conn)
        .await?;
    let (site, version) = sqlx::query_as::<_, (String, i64)>(
        "SELECT site,schema_version FROM terra_identity WHERE singleton=1",
    )
    .fetch_one(&mut conn)
    .await?;
    ensure!(
        site == a["site"] && version == 1,
        "Operator identity mismatch"
    );
    ensure!(
        sqlx::query_scalar::<_, String>("PRAGMA integrity_check")
            .fetch_one(&mut conn)
            .await?
            == "ok",
        "Database integrity check failed"
    );
    for sql in [
        "SELECT id,created,contact,message,closed,revision FROM terra_inbox LIMIT 0",
        "SELECT id,revision,closed,changed FROM terra_inbox_events LIMIT 0",
    ] {
        sqlx::query(sql).execute(&mut conn).await?;
    }
    // Older Operator releases predate the ledger. If present it must be
    // an exact prefix of the migrations understood by this installer.
    let ledger = sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='terra_migrations'",
    )
    .fetch_one(&mut conn)
    .await?;
    if ledger != 0 {
        let history = sqlx::query_as::<_, (i64, String)>(
            "SELECT version,digest FROM terra_migrations ORDER BY version LIMIT 1025",
        )
        .fetch_all(&mut conn)
        .await?;
        let expected = pg_state::schema::contract(crate::sealed::hash);
        ensure!(
            history.len() < expected.len()
                && history
                    .iter()
                    .enumerate()
                    .all(|(i, (v, d))| *v == i as i64 + 1 && *d == expected[i + 1]),
            "Invalid snapshot migration history"
        );
    }
    // Never resurrect bearer sessions or unused invitations after a recovery.
    for (table, purge, count_rows) in [
        (
            "terra_member_proofs",
            "DELETE FROM terra_member_proofs",
            "SELECT COUNT(*) FROM terra_member_proofs",
        ),
        (
            "terra_member_sessions",
            "DELETE FROM terra_member_sessions",
            "SELECT COUNT(*) FROM terra_member_sessions",
        ),
        (
            "terra_invites",
            "DELETE FROM terra_invites",
            "SELECT COUNT(*) FROM terra_invites",
        ),
    ] {
        let present = sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?",
        )
        .bind(table)
        .fetch_one(&mut conn)
        .await?;
        if present == 0 {
            continue;
        }
        if !restore {
            sqlx::query("PRAGMA secure_delete=ON")
                .execute(&mut conn)
                .await?;
            sqlx::query(purge).execute(&mut conn).await?;
        }
        let count = sqlx::query_scalar::<_, i64>(count_rows)
            .fetch_one(&mut conn)
            .await?;
        ensure!(count == 0, "Snapshot contains active credentials");
    }
    conn.close().await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::File::open(&copy)?.sync_all()?;
    let hash = backup::checksum(&copy)?;
    if restore {
        ensure!(hash == a["sha256"], "Changed snapshot")
    }
    std::fs::hard_link(&copy, target)?;
    #[cfg(unix)]
    {
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        std::fs::File::open(parent)?.sync_all()?;
    }
    Ok(json!({"site":site,"schema":version,"sha256":hash}))
}
#[cfg(target_os = "linux")]
async fn verify_backup(path: &std::path::Path, site: &str, contract: &[String]) -> Result<()> {
    use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
    use std::io::Read;
    let mut header = [0; 16];
    std::fs::File::open(path)?.read_exact(&mut header)?;
    if &header != b"SQLite format 3\0" {
        return pg_state::check_identity(path, site, contract);
    }
    let mut db = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(path)
            .read_only(true)
            .immutable(true),
    )
    .await?;
    sqlx::query("PRAGMA trusted_schema=OFF")
        .execute(&mut db)
        .await?;
    let ids = sqlx::query_as::<_, (i64, String, i64)>(
        "SELECT singleton,site,schema_version FROM terra_identity LIMIT 2",
    )
    .fetch_all(&mut db)
    .await?;
    ensure!(
        ids == [(1, site.to_owned(), 1)],
        "Operator identity mismatch"
    );
    let history = sqlx::query_as::<_, (i64, String)>(
        "SELECT version,digest FROM terra_migrations ORDER BY version LIMIT 1025",
    )
    .fetch_all(&mut db)
    .await?;
    ensure!(
        history.len() + 1 == contract.len()
            && history
                .iter()
                .enumerate()
                .all(|(i, (v, h))| *v == i as i64 + 1 && h == &contract[i + 1]),
        "Operator snapshot schema mismatch"
    );
    Ok(())
}
#[cfg(not(target_os = "linux"))]
pub(super) async fn run(_: &Options, _: &str, _: &V) -> Result<V> {
    bail!("Requires Linux")
}

#[cfg(target_os = "linux")]
pub(super) async fn run(opts: &Options, n: &str, a: &V) -> Result<V> {
    use crate::sealed;
    use std::{fs, io::Write, os::unix::fs::PermissionsExt, path::Path};
    let root = Path::new(string(a, "directory")?);
    ensure!(
        root.is_dir() && !root.is_symlink() && root.metadata()?.permissions().mode() & 0o022 == 0,
        "Provide a protected installer-owned directory"
    );
    let lock = fs::File::open(root)?;
    lock.try_lock()?;
    let site = string(a, "site")?;
    let key = data_encoding::HEXLOWER.decode(string(a, "verify_key")?.as_bytes())?;
    let profile = string(a, "profile")?;
    ensure!(
        sealed::identifier(site) && key.len() == 32 && matches!(profile, "strict" | "operator"),
        "Invalid trust policy"
    );
    let store = root.join("releases");
    let link = root.join("current");
    ensure!(!store.is_symlink(), "Unsafe release folder");
    let selected = if link.is_symlink() {
        Some(fs::read_link(&link)?)
    } else {
        None
    };
    let mut active_models = BTreeMap::new();
    let mut highest = 0;
    let mut known = BTreeMap::new();
    let mut contracts = BTreeMap::new();
    if store.try_exists()? {
        for item in fs::read_dir(&store)? {
            let path = item?.path();
            let leaf = path
                .file_name()
                .unwrap()
                .to_str()
                .context("Non-UTF8 slot")?;
            if leaf.starts_with(".stage") {
                continue;
            }
            ensure!(
                leaf.len() == 64
                    && data_encoding::HEXLOWER.decode(leaf.as_bytes()).is_ok()
                    && !path.is_symlink()
                    && path.is_dir(),
                "Unexpected release entry"
            );
            let app = path.join("app");
            ensure!(
                app.is_file() && !app.is_symlink() && app.metadata()?.len() <= sealed::MAX,
                "Invalid installed release"
            );
            let raw = fs::read(&app)?;
            ensure!(sealed::hash(&raw) == leaf, "Changed installed release");
            let data = sealed::verify(&raw, &key, site)?;
            ensure!(data.profile == profile, "Incompatible profile");
            if selected.as_deref() == Some(Path::new("releases").join(leaf).as_path()) {
                active_models = data.features.models;
            }
            contracts.insert(leaf.to_owned(), data.state_schema);
            highest = highest.max(data.sequence);
            known.insert(leaf.to_owned(), data.sequence);
        }
    }
    let mut active = "none".to_owned();
    if let Some(dest) = selected {
        let id = dest
            .file_name()
            .and_then(|v| v.to_str())
            .context("Invalid link")?;
        ensure!(
            known.contains_key(id) && dest == Path::new("releases").join(id),
            "Untrusted active release"
        );
        active = id.to_owned();
    } else {
        ensure!(!link.try_exists()?, "Current must be a release link")
    }
    let mut info =
        json!({"site":site,"profile":profile,"current":active,"highest":highest,"installed":known});
    let pending = rollout::pending(root)?;
    if let Some(record) = &pending {
        let old = string(record, "previous")?;
        let next = string(record, "candidate")?;
        ensure!(
            known.contains_key(old)
                && known.contains_key(next)
                && old != next
                && (active == old || active == next),
            "Rollout journal does not match installed history"
        );
        info["interrupted"] = record.clone();
    }
    info["active_schema"] = json!(contracts.get(&active));
    if n == "release.status" {
        return Ok(info);
    }
    if n == "release.probe" {
        ensure!(active != "none", "Not deployed");
        let socket = string(a, "socket")?;
        rollout::probe(Path::new(socket), &active)?;
        if let Some(hash) = a.get("acknowledge") {
            let change = pending.as_ref().context("No interrupted rollout")?;
            ensure!(
                opts.confirm
                    && opts.remote.is_none()
                    && hash == &active
                    && change["socket"] == socket,
                "Confirm current release and recorded service socket"
            );
            rollout::clear(root)?;
            info["interrupted"] = V::Null;
            info["acknowledged"] = json!(true);
        }
        info["ready"] = json!(true);
        return Ok(info);
    }
    ensure!(
        pending.is_none(),
        "RECOVERY_REQUIRED: inspect release status, restore service readiness and acknowledge with release probe"
    );
    if n == "release.rollback" {
        ensure!(
            !string(a, "app")?.contains("://"),
            "Rollback must use an installed local application"
        )
    }
    let (raw, next) = build::inspect(a).await?;
    ensure!(next.profile == profile, "Profile mismatch");
    ensure!(
        build::host_image(&raw),
        "Application does not match the deployment OS or CPU"
    );
    let id = sealed::hash(&raw);
    let installed = known.contains_key(&id);
    let (change, compatible, reversible) = if profile == "operator" {
        transition(
            contracts.get(&active).map(Vec::as_slice),
            &next.state_schema,
        )
    } else {
        ("stateless", true, true)
    };
    info["schema_transition"] = json!(change);
    info["schema_reversible"] = json!(reversible);
    let review = models::review(&active_models, &next.features.models);
    info["incompatible_fields"] = json!(review.incompatible);
    info["new_public_fields"] = json!(review.exposed);
    info["models_reversible"] = json!(review.reversible);
    let forward = compatible
        && review.incompatible.is_empty()
        && (next.sequence > highest || installed && next.sequence == highest && active == "none");
    let back = reversible
        && review.reversible
        && installed
        && known.get(&active).is_some_and(|seq| *seq > next.sequence);
    info["candidate"] = build::report(&raw, &next);
    info["can_activate"] = json!(forward);
    info["can_rollback"] = json!(back);
    if n == "release.plan" {
        return Ok(info);
    }
    ensure!(
        opts.confirm && (n == "release.rollout" || a["stopped"] == true) && opts.remote.is_none(),
        "Confirm managed rollout or stopped offline activation"
    );
    ensure!(
        a["expect"] == active && a["sha256"] == id,
        "PLAN_CHANGED: review installed and candidate hashes"
    );
    ensure!(
        review.incompatible.is_empty(),
        "MODEL_CONFLICT: review incompatible_fields before migrating data"
    );
    ensure!(
        n == "release.activate" || review.reversible,
        "MODEL_CONFLICT: automatic reversal requires compatible record fields and identical public projections"
    );
    ensure!(
        if n == "release.rollback" {
            back
        } else {
            forward
        },
        "Release order violation"
    );
    let service = if n == "release.rollout" {
        if profile == "operator" {
            ensure!(
                reversible,
                "Managed rollout needs an identical signed state schema; use an offline upgrade after recovery rehearsal"
            );
            let path = Path::new(string(a, "backup")?);
            ensure!(
                path.is_absolute()
                    && path.is_file()
                    && !path.is_symlink()
                    && path.metadata()?.len() > 0
                    && backup::checksum(path)? == string(a, "backup_sha256")?,
                "Provide a verified external Operator backup"
            );
            verify_backup(path, site, &next.state_schema).await?;
        } else {
            ensure!(
                a.get("backup").is_none() && a.get("backup_sha256").is_none(),
                "Unexpected backup for Strict"
            )
        }
        Some(rollout::Service::checked(
            root,
            site,
            &active,
            profile,
            a["socket_activation"] == true,
        )?)
    } else {
        None
    };
    let snapshot = if service.is_some() {
        a["backup_sha256"].clone()
    } else if a.get("database").is_some() || a.get("backup").is_some() {
        ensure!(
            profile == "operator",
            "SQLite backup only applies to Operator"
        );
        let args = json!({"site":site,"database":string(a,"database")?,"output":string(a,"backup")?,"stopped":true});
        snapshot(opts, &args, false).await?
    } else {
        V::Null
    };
    if !store.try_exists()? {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o755).create(&store)?;
    }
    if !installed {
        let temp = tempfile::Builder::new()
            .prefix(".stage")
            .tempdir_in(&store)?;
        fs::set_permissions(temp.path(), fs::Permissions::from_mode(0o755))?;
        let path = temp.path().join("app");
        let mut f = fs::File::create_new(&path)?;
        f.write_all(&raw)?;
        f.set_permissions(fs::Permissions::from_mode(0o555))?;
        f.sync_all()?;
        fs::File::open(temp.path())?.sync_all()?;
        fs::rename(temp.path(), store.join(&id))?;
        fs::File::open(&store)?.sync_all()?;
    }
    if let Some(unit) = &service {
        unit.upgrade(root, &active, &id)?;
    } else {
        rollout::select(root, &id)?;
    }
    Ok(
        json!({"previous":active,"current":id,"sequence":next.sequence,"ready":service.is_some(),"snapshot":snapshot}),
    )
}
