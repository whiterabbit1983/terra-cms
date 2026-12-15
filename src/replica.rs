//! Public page nodes never register the management routes or run maintenance.
use crate::{SAVE, SITE, Site, Store, db, site};
use sqlx::{Error, Result, any::AnyPoolOptions, query_scalar};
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

async fn latest(store: &Store) -> Result<u64> {
    let version:i64=query_scalar("SELECT max(version) FROM site_commits WHERE NOT EXISTS (SELECT 1 FROM packages WHERE enabled=1)").fetch_one(&store.0).await?;
    u64::try_from(version).map_err(|_| Error::Protocol("Invalid site version".into()))
}

pub async fn attach(url: &str) -> Result<(Store, Site)> {
    sqlx::any::install_default_drivers();
    let pool = AnyPoolOptions::new()
        .max_connections(4)
        .connect(url)
        .await?;
    let store = Store(pool);
    let initial = store.revision(latest(&store).await?).await?;
    Ok((store, initial))
}

pub async fn refresh() -> Result<()> {
    let version = latest(db()).await?;
    if version == site().version {
        return Ok(());
    }
    let _guard = SAVE.lock().await;
    let version = latest(db()).await?;
    let old = site();
    if version == old.version {
        return Ok(());
    }
    if version < old.version {
        return Err(Error::Protocol("Database moved backwards".into()));
    }
    let mut next = db().revision(version).await?;
    if next.version != version {
        return Err(Error::Protocol("Invalid snapshot".into()));
    }
    next.validate().map_err(|msg| Error::Protocol(msg.into()))?;
    next.prepare_routes();
    *SITE.get().unwrap().write().unwrap() = Arc::new(next);
    Ok(())
}
