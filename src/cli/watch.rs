use super::*;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
pub(super) static ASSETS: LazyLock<std::sync::RwLock<static_files::Assets>> =
    LazyLock::new(Default::default);
// Raw source identity is independent from the last successfully rendered preview.
pub(super) static SOURCES: std::sync::RwLock<V> = std::sync::RwLock::new(V::Null);
pub(super) static GENERATION: AtomicU64 = AtomicU64::new(1);
pub(super) fn interval(a: &V) -> Result<Duration> {
    Ok(Duration::from_millis(
        a["interval"]
            .as_u64()
            .filter(|v| (250..=60000).contains(v))
            .context("Interval 250..60000 ms")?,
    ))
}
pub(super) async fn watch(root: PathBuf, delay: Duration, preview: bool) -> Result<V> {
    let mut previous = String::new();
    loop {
        let path = root.clone();
        let result = tokio::task::spawn_blocking(move || -> Result<_> {
            let site = starter::load_observed(&path, |files| {
                if preview {
                    let hashes = project::hashes(files);
                    *SOURCES.write().unwrap() = hashes;
                }
            })?;
            let files = static_files::preview(&path)?;
            let hashes = files
                .iter()
                .map(|(k, (_, v))| (k, assets::sha(v)))
                .collect::<BTreeMap<_, _>>();
            let key = assets::sha(&serde_json::to_vec(&(&site, hashes))?);
            Ok((key, site, files))
        })
        .await?;
        match result {
            Ok((key, site, files)) if key != previous => {
                if preview {
                    *crate::SITE.get().unwrap().write().unwrap() = Arc::new(site);
                    *ASSETS.write().unwrap() = files;
                    GENERATION.fetch_add(1, Ordering::Relaxed);
                }
                previous = key;
                eprintln!("Validated workspace {}", &previous[..12]);
            }
            Err(e) => {
                let msg = format!("Rejected: {e}");
                if msg != previous {
                    eprintln!("{msg}");
                    previous = msg
                }
            }
            _ => {}
        }
        tokio::select! {_=tokio::signal::ctrl_c()=>return Ok(json!({"stopped":true})),_=tokio::time::sleep(delay)=>{}}
    }
}
