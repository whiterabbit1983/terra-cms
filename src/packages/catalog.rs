//! The browser selects a reviewed file by digest, never by filesystem path.
use super::{Package, Result, Value, decode, installed, json};
use semver::Version;
use std::io::Read;

mod remote;

pub(super) async fn scan() -> Result<Vec<(String, Package)>> {
    if std::env::var_os("TERRA_REPOSITORY_URL").is_some()
        || std::env::var_os("TERRA_REPOSITORIES").is_some()
    {
        return remote::fetch().await;
    }
    tokio::task::spawn_blocking(|| {
        let Some(dir) = std::env::var_os("TERRA_PACKAGE_CATALOG") else {
            return Ok(Vec::new());
        };
        let entries = std::fs::read_dir(dir).map_err(|_| "Catalog unavailable")?;
        let mut files = vec![];
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|t| t.is_file())
                || !entry.path().extension().is_some_and(|e| e == "json")
            {
                continue;
            }
            if files.len() >= 64 {
                return Err("Maximum 64 catalog packages");
            }
            let mut raw = String::new();
            std::fs::File::open(entry.path())
                .and_then(|f| f.take(1_500_001).read_to_string(&mut raw))
                .map_err(|_| "Invalid catalog file")?;
            if raw.len() > 1_500_000 {
                return Err("Catalog file too large");
            }
            let p = decode(&raw)?;
            Version::parse(&p.version).map_err(|_| "Catalog requires semantic versions")?;
            files.push((crate::store::digest(&raw), p));
        }
        files.sort_by(|a, b| {
            a.1.name.cmp(&b.1.name).then_with(|| {
                Version::parse(&b.1.version)
                    .unwrap()
                    .cmp(&Version::parse(&a.1.version).unwrap())
            })
        });
        Ok(files)
    })
    .await
    .map_err(|_| "Cannot read catalog")?
}

pub(super) async fn list() -> Result<Value> {
    let packages = installed().await?;
    let mut entries = vec![];
    for (digest, p) in scan().await? {
        let current = packages
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == p.name)
            .and_then(|v| v["version"].as_str());
        let newer = current
            .and_then(|v| Version::parse(v).ok())
            .is_some_and(|v| {
                Version::parse(&p.version)
                    .unwrap()
                    .cmp_precedence(&v)
                    .is_gt()
            });
        entries.push(json!({"signed":!p.repository.is_empty(),"repository":p.repository,"name":p.name,"version":p.version,"events":p.events,"requires":p.requires,"digest":digest,"current":current,"newer":newer}));
    }
    Ok(json!(entries))
}

pub(super) async fn find(digest: String) -> Result<Package> {
    scan()
        .await?
        .into_iter()
        .find(|(hash, _)| *hash == digest)
        .map(|(_, p)| p)
        .ok_or("Каталог изменился. Обновите список.")
}
