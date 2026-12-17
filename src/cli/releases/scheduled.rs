//! Called by an external timer. A private directory belongs to one site/backend.
use super::*;
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub(in crate::cli) async fn run(opts: &Options, a: &V) -> Result<V> {
    ensure!(
        opts.confirm && opts.remote.is_none(),
        "Confirm local snapshot schedule"
    );
    let site = string(a, "site")?;
    let db = string(a, "database")?;
    let folder = Path::new(string(a, "directory")?);
    let hours = a["hours"].as_u64().context("Expected hours")?;
    let keep = a["keep"].as_u64().context("Expected keep")?;
    ensure!(
        crate::sealed::identifier(site)
            && (1..=8760).contains(&hours)
            && (keep == 0 || (2..=10000).contains(&keep)),
        "Expected site, hours 1–8760 and keep 0 or 2–10000"
    );
    let backend = if db.starts_with("postgres:") {
        "pg"
    } else {
        "sqlite"
    };
    let meta = folder.symlink_metadata()?;
    // SAFETY: geteuid takes no arguments and cannot fail.
    ensure!(
        folder.is_absolute()
            && meta.is_dir()
            && meta.mode() & 0o077 == 0
            && meta.uid() == unsafe { libc::geteuid() },
        "Expected an absolute owner-only backup directory"
    );
    let lock = fs::File::open(folder)?;
    lock.try_lock()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let prefix = format!("terra-state.{site}.{backend}.");
    let mut history = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let name = path.file_name().unwrap().to_string_lossy();
        if !name.starts_with("terra-state.") {
            continue;
        }
        let (stamp, digest) = name
            .strip_prefix(&prefix)
            .and_then(|tail| tail.split_once('.'))
            .context("Foreign snapshot or invalid name")?;
        let epoch = stamp.parse::<u64>()?;
        let m = path.symlink_metadata()?;
        ensure!(
            epoch <= now
                && stamp == format!("{epoch:020}")
                && digest.len() == 64
                && data_encoding::HEXLOWER.decode(digest.as_bytes()).is_ok()
                && m.is_file()
                && m.uid() == meta.uid()
                && m.mode() & 0o077 == 0
                && m.nlink() == 1,
            "Unsafe snapshot history"
        );
        history.push((epoch, digest.to_owned(), path));
    }
    history.sort_unstable();
    let mut removed = 0;
    if let Some((epoch, digest, path)) = history.last() {
        ensure!(
            backup::checksum(path)? == *digest,
            "Latest snapshot checksum mismatch"
        );
        if now - epoch < hours * 3600 {
            return Ok(
                json!({"created":false,"site":site,"path":path,"sha256":digest,"next":epoch+hours*3600}),
            );
        }
    }
    let stage = tempfile::tempdir_in(folder)?;
    let temp = stage.path().join("snapshot");
    let report = super::transfer(&json!({"site":site,"database":db,"output":temp}), false).await?;
    let digest = string(&report, "sha256")?;
    ensure!(
        backup::checksum(&temp)? == digest,
        "Snapshot checksum mismatch"
    );
    let path = folder.join(format!("{prefix}{now:020}.{digest}"));
    fs::hard_link(&temp, &path)?;
    fs::remove_file(&temp)?;
    lock.sync_all()?;
    if keep > 0 && history.len() >= keep as usize {
        // Never prune until the new copy is durable and all old hashes agree.
        for (_, hash, file) in &history {
            ensure!(
                backup::checksum(file)? == *hash,
                "Snapshot history damaged; new copy saved, pruning refused"
            );
        }
        for (_, _, file) in &history[..history.len() + 1 - keep as usize] {
            fs::remove_file(file)?;
            removed += 1;
        }
        lock.sync_all()?;
    }
    Ok(
        json!({"created":true,"site":site,"path":path,"sha256":digest,"next":now+hours*3600,"removed":removed}),
    )
}
