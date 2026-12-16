//! Public page nodes never register the management routes or run maintenance.
use crate::{SAVE, SITE, Site, Store, db, site};
use sqlx::{Error, Result, any::AnyPoolOptions, query_as};
use std::sync::{Arc, OnceLock};

static PUBLIC: OnceLock<bool> = OnceLock::new();
pub fn configure() {
    PUBLIC
        .set(match std::env::var_os("TERRA_PUBLIC_REPLICA") {
            None => false,
            Some(flag) if flag == "1" => true,
            _ => panic!("Use TERRA_PUBLIC_REPLICA=1 or unset the variable"),
        })
        .unwrap();
}
pub fn enabled() -> bool {
    PUBLIC.get().copied().unwrap_or(false)
}

use std::sync::atomic::{AtomicI64, Ordering};
static SEEN: AtomicI64 = AtomicI64::new(-1);

pub async fn bump(conn: &mut sqlx::AnyConnection) -> Result<()> {
    if sqlx::query("UPDATE cache_clock SET epoch=epoch+1 WHERE id=1")
        .execute(conn)
        .await?
        .rows_affected()
        != 1
    {
        return Err(Error::RowNotFound);
    }
    Ok(())
}
pub async fn clear() -> Result<()> {
    let mut conn = db().0.acquire().await?;
    bump(&mut conn).await?;
    local_clear();
    Ok(())
}
fn local_clear() {
    *crate::CACHE.lock().unwrap() = Default::default();
    crate::render::fragments::clear();
}
async fn latest(store: &Store) -> Result<(u64, i64)> {
    let (version, epoch): (i64, i64) = query_as(
        "SELECT (SELECT max(version) FROM site_commits),epoch FROM cache_clock WHERE id=1",
    )
    .fetch_one(&store.0)
    .await?;
    Ok((
        u64::try_from(version).map_err(|_| Error::Protocol("Invalid site version".into()))?,
        epoch,
    ))
}

pub async fn attach(url: &str) -> Result<(Store, Site)> {
    sqlx::any::install_default_drivers();
    let pool = AnyPoolOptions::new()
        .max_connections(4)
        .connect(url)
        .await?;
    crate::schema::migrate(&pool, url.starts_with("sqlite:"), "check").await?;
    let store = Store::from(pool);
    let initial = store.snapshot(latest(&store).await?.0, true).await?;
    Ok((store, initial))
}

/// Readiness, not leader election: the writer checks the durable head, while a
/// replica first performs the same refresh as a public request.
pub async fn ready() -> axum::response::Response {
    use axum::{http::StatusCode as Code, response::IntoResponse};
    let probe = async {
        if enabled() {
            refresh().await?
        }
        let (v, epoch) = latest(db()).await?;
        Ok::<bool, Error>(
            site().version == v && (!enabled() || epoch == SEEN.load(Ordering::Acquire)),
        )
    };
    let status = if matches!(
        tokio::time::timeout(std::time::Duration::from_secs(3), probe).await,
        Ok(Ok(true))
    ) {
        Code::NO_CONTENT
    } else {
        Code::SERVICE_UNAVAILABLE
    };
    (
        status,
        [
            ("cache-control", "no-store"),
            ("x-terra-role", if enabled() { "replica" } else { "writer" }),
        ],
    )
        .into_response()
}
pub async fn refresh() -> Result<()> {
    let (version, epoch) = latest(db()).await?;
    if version == site().version && epoch == SEEN.load(Ordering::Acquire) {
        return Ok(());
    }
    let _guard = SAVE.lock().await;
    let (version, epoch) = latest(db()).await?;
    let old = site();
    if epoch != SEEN.load(Ordering::Acquire) {
        crate::packages::load()
            .await
            .map_err(|msg| Error::Protocol(msg.into()))?;
        local_clear();
        SEEN.store(epoch, Ordering::Release);
    }
    if version == old.version {
        return Ok(());
    }
    if version < old.version {
        return Err(Error::Protocol("Database moved backwards".into()));
    }
    let mut next = db().snapshot(version, true).await?;
    if next.version != version {
        return Err(Error::Protocol("Invalid snapshot".into()));
    }
    next.validate().map_err(|msg| Error::Protocol(msg.into()))?;
    next.prepare_routes();
    *SITE.get().unwrap().write().unwrap() = Arc::new(next);
    crate::site::search::schedule();
    Ok(())
}
