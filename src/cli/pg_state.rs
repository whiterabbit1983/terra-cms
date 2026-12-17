//! Offline logical PostgreSQL transfer. Only compiled schema and fixed COPY commands.
use super::*;
use futures_util::TryStreamExt;
use sqlx::{Connection, PgConnection};
use std::{
    io::{Read, Write},
    path::Path,
};
#[path = "../runtime/office/schema.rs"]
pub(super) mod schema;
use schema::*;

const MAGIC: &[u8] = b"TERRA-PG-STATE-01";
const TRANSIENT: &[&str] = &[
    "terra_invites",
    "terra_member_sessions",
    "terra_member_proofs",
];
fn tables() -> impl Iterator<Item = &'static str> {
    [IDENTITY, LEDGER]
        .into_iter()
        .chain(
            INBOX
                .iter()
                .chain(SHOP)
                .chain(MEMBERS)
                .chain(MIGRATIONS.iter().flat_map(|x| x.iter()))
                .copied(),
        )
        .filter_map(|s| s.strip_prefix("CREATE TABLE "))
        .map(|s| {
            s.split_once('(')
                .unwrap()
                .0
                .split_whitespace()
                .last()
                .unwrap()
        })
}
async fn verify(db: &mut PgConnection, site: &str) -> Result<()> {
    let identity = sqlx::query_as::<_, (i64, String, i64)>(
        "SELECT singleton,site,schema_version FROM terra_identity LIMIT 2",
    )
    .fetch_all(&mut *db)
    .await?;
    ensure!(
        identity == [(1, site.to_owned(), 1)],
        "Operator identity mismatch"
    );
    let history = sqlx::query_as::<_, (i64, String)>(
        "SELECT version,digest FROM terra_migrations ORDER BY version",
    )
    .fetch_all(&mut *db)
    .await?;
    ensure!(
        history.len() == MIGRATIONS.len()
            && history
                .iter()
                .enumerate()
                .all(|(i, (v, d))| *v == i as i64 + 1
                    && *d == crate::sealed::hash(MIGRATIONS[i].join("\n").as_bytes())),
        "Unsupported Operator migration history"
    );
    let names=sqlx::query_scalar::<_,String>("SELECT relname::text FROM pg_class WHERE relnamespace='public'::regnamespace AND relkind IN ('r','p','f','v','m','S')").fetch_all(&mut *db).await?;
    let has_members = names.iter().any(|s| {
        MEMBERS
            .iter()
            .any(|sql| sql.starts_with("CREATE TABLE ") && sql.contains(&format!(" {s}(")))
    });
    for name in tables() {
        ensure!(
            names.iter().any(|s| s == name)
                || MEMBERS.iter().any(|s| s.contains(&format!(" {name}("))) && !has_members,
            "Missing Operator table"
        );
    }
    ensure!(
        names.iter().all(|s| tables().any(|t| t == s)),
        "Unexpected relations in public schema"
    );
    Ok(())
}
// Read the first two bounded COPY streams independently of a running PostgreSQL server.
// Both tables have exactly three non-null columns; row order is not guaranteed.
pub(super) fn check_identity(path: &Path, site: &str, contract: &[String]) -> Result<()> {
    let mut f = std::fs::File::open(path)?;
    let mut header = [0; MAGIC.len()];
    f.read_exact(&mut header)?;
    ensure!(header == MAGIC, "Invalid archive header");
    let mut rows = || -> Result<BTreeMap<i64, (String, i64)>> {
        let mut bytes = Vec::new();
        loop {
            let mut size = [0; 4];
            f.read_exact(&mut size)?;
            let n = u32::from_le_bytes(size) as usize;
            if n == 0 {
                break;
            }
            let start = bytes.len();
            ensure!(n <= 65536 && start + n <= 131072, "Invalid metadata frame");
            bytes.resize(start + n, 0);
            f.read_exact(&mut bytes[start..])?;
        }
        let mut data = bytes
            .strip_prefix(b"PGCOPY\n\xff\r\n\0\0\0\0\0\0\0\0\0")
            .context("Invalid COPY header")?;
        let mut result = BTreeMap::new();
        while data != [255, 255] {
            data = data.strip_prefix(&[0, 3]).context("Invalid metadata row")?;
            let mut field = || -> Result<&[u8]> {
                let mut len = [0; 4];
                data.read_exact(&mut len)?;
                let (value, rest) = data
                    .split_at_checked(u32::from_be_bytes(len) as usize)
                    .context("Invalid metadata length")?;
                data = rest;
                Ok(value)
            };
            let id = i64::from_be_bytes(field()?.try_into()?);
            let text = std::str::from_utf8(field()?)?.to_owned();
            let version = i64::from_be_bytes(field()?.try_into()?);
            ensure!(
                result.insert(id, (text, version)).is_none(),
                "Duplicate metadata row"
            );
        }
        Ok(result)
    };
    ensure!(
        rows()? == BTreeMap::from([(1, (site.to_owned(), 1))]),
        "Operator identity mismatch"
    );
    let ledger = rows()?;
    ensure!(
        ledger.len() + 1 == contract.len()
            && ledger
                .iter()
                .enumerate()
                .all(|(i, (v, (hash, _)))| *v == i as i64 + 1 && hash == &contract[i + 1]),
        "Operator snapshot schema mismatch"
    );
    Ok(())
}
async fn dump(db: &mut PgConnection, path: &Path, site: &str) -> Result<String> {
    verify(db, site).await?;
    let mut file = tempfile::NamedTempFile::new_in(path.parent().context("Backup directory")?)?;
    file.write_all(MAGIC)?;
    let members =
        sqlx::query_scalar::<_, bool>("SELECT to_regclass('public.terra_members') IS NOT NULL")
            .fetch_one(&mut *db)
            .await?;
    for name in tables().filter(|t| !TRANSIENT.contains(t)) {
        if members || !matches!(name, "terra_members" | "terra_member_orders") {
            let mut rows = db
                .copy_out_raw(&format!("COPY public.{name} TO STDOUT (FORMAT binary)"))
                .await?;
            while let Some(row) = rows.try_next().await? {
                for chunk in row.chunks(65536) {
                    file.write_all(&(chunk.len() as u32).to_le_bytes())?;
                    file.write_all(chunk)?;
                }
            }
        }
        file.write_all(&0u32.to_le_bytes())?;
    }
    file.as_file().sync_all()?;
    check_identity(file.path(), site, &contract(crate::sealed::hash))?;
    let hash = backup::checksum(file.path())?;
    file.persist_noclobber(path)?;
    #[cfg(unix)]
    std::fs::File::open(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?
    .sync_all()?;
    Ok(hash)
}
async fn restore(db: &mut PgConnection, path: &Path, site: &str, hash: &str) -> Result<()> {
    ensure!(
        path.is_file() && !path.is_symlink() && backup::checksum(path)? == hash,
        "Snapshot checksum mismatch"
    );
    ensure!(
        sqlx::query_scalar::<_, bool>(
            "SELECT NOT EXISTS(SELECT FROM pg_class WHERE relnamespace='public'::regnamespace)"
        )
        .fetch_one(&mut *db)
        .await?,
        "Restore requires an empty public schema"
    );
    for sql in [IDENTITY, LEDGER].into_iter().chain(
        INBOX
            .iter()
            .chain(SHOP)
            .chain(MEMBERS)
            .chain(MIGRATIONS.iter().flat_map(|x| x.iter()))
            .copied(),
    ) {
        sqlx::query(sql).execute(&mut *db).await?;
    }
    let mut file = std::fs::File::open(path)?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0u8; 65536];
    file.read_exact(&mut buf[..MAGIC.len()])?;
    ensure!(&buf[..MAGIC.len()] == MAGIC, "Invalid archive header");
    digest.update(MAGIC);
    for name in tables().filter(|t| !TRANSIENT.contains(t)) {
        let mut len = [0; 4];
        file.read_exact(&mut len)?;
        digest.update(&len);
        if len == [0; 4] {
            ensure!(
                matches!(name, "terra_members" | "terra_member_orders"),
                "Missing table data"
            );
            continue;
        }
        let mut copy = db
            .copy_in_raw(&format!("COPY public.{name} FROM STDIN (FORMAT binary)"))
            .await?;
        while len != [0; 4] {
            let size = u32::from_le_bytes(len) as usize;
            ensure!(size <= buf.len(), "Invalid archive frame");
            file.read_exact(&mut buf[..size])?;
            digest.update(&buf[..size]);
            copy.send(&buf[..size]).await?;
            file.read_exact(&mut len)?;
            digest.update(&len);
        }
        copy.finish().await?;
    }
    ensure!(
        file.read(&mut buf)? == 0
            && data_encoding::HEXLOWER.encode(digest.finish().as_ref()) == hash,
        "Archive changed during restore"
    );
    verify(db, site).await
}
pub(super) async fn run(a: &V, restoring: bool) -> Result<V> {
    let (spec, path, var) = if restoring {
        ("output", "database", "TERRA_RESTORE_URL")
    } else {
        ("database", "output", "TERRA_SNAPSHOT_URL")
    };
    let name = string(a, spec)?
        .strip_prefix("postgres:")
        .context("Expected postgres:dbname")?;
    ensure!(
        !name.is_empty() && !matches!(name, "postgres" | "template0" | "template1"),
        "Expected dedicated database"
    );
    let site = string(a, "site")?;
    let path = Path::new(string(a, path)?);
    let mut db = PgConnection::connect(&env::var(var)?)
        .await
        .map_err(|_| anyhow::anyhow!("Cannot connect to Operator database"))?;
    let mut tx = db.begin().await?;
    if !restoring {
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("SET LOCAL row_security=off")
        .execute(&mut *tx)
        .await?;
    sqlx::query("SET LOCAL search_path=public")
        .execute(&mut *tx)
        .await?;
    sqlx::query("SET LOCAL lock_timeout='5s'")
        .execute(&mut *tx)
        .await?;
    ensure!(
        sqlx::query_scalar::<_, String>("SELECT current_database()::text")
            .fetch_one(&mut *tx)
            .await?
            == name,
        "Database name mismatch"
    );
    let hash = if restoring {
        let hash = string(a, "sha256")?;
        restore(&mut tx, path, site, hash).await?;
        hash.into()
    } else {
        dump(&mut tx, path, site).await?
    };
    tx.commit().await?;
    Ok(
        json!({"site":site,"schema":1,"migrations":MIGRATIONS.len(),"sha256":hash,"backend":"postgres"}),
    )
}
