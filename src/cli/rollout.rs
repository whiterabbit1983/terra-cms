//! Managed Linux systemd upgrades. No shell, paths or service commands supplied by the site.
use super::*;
use std::{
    fs,
    io::{Read, Write},
    os::unix::{
        fs::{MetadataExt, symlink},
        net::UnixStream,
    },
    path::Path,
    time::{Duration, Instant},
};

const JOURNAL: &str = ".terra-rollout.json";

pub(super) fn pending(root: &Path) -> Result<Option<V>> {
    let path = root.join(JOURNAL);
    ensure!(!path.is_symlink(), "Unsafe rollout journal");
    if !path.try_exists()? {
        return Ok(None);
    }
    let metadata = path.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() <= 4096 && metadata.mode() & 0o077 == 0,
        "Invalid rollout journal"
    );
    Ok(Some(serde_json::from_slice(&fs::read(path)?)?))
}
fn record(root: &Path, change: &V) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    serde_json::to_writer(&mut tmp, change)?;
    tmp.as_file_mut().sync_all()?;
    tmp.persist_noclobber(root.join(JOURNAL))?;
    fs::File::open(root)?.sync_all()?;
    Ok(())
}
pub(super) fn clear(root: &Path) -> Result<()> {
    fs::remove_file(root.join(JOURNAL))?;
    fs::File::open(root)?.sync_all()?;
    Ok(())
}
#[cfg(test)]
#[test]
fn durable_journal_never_overwrites_an_interrupted_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let change = json!({"previous":"old","candidate":"next","socket":"/run/terra-site.sock"});
    record(root, &change).unwrap();
    assert!(record(root, &json!({})).is_err());
    assert_eq!(pending(root).unwrap(), Some(change));
    clear(root).unwrap();
    assert!(pending(root).unwrap().is_none());
}

pub(super) fn probe(socket: &Path, expected: &str) -> Result<()> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut response = String::new();
    stream.take(8192).read_to_string(&mut response)?;
    let (headers, _) = response
        .split_once("\r\n\r\n")
        .context("Incomplete health response")?;
    ensure!(
        headers.starts_with("HTTP/1.1 204 ")
            && headers
                .lines()
                .any(|line| line == format!("x-terra-release: {expected}")),
        "Selected release is not ready"
    );
    Ok(())
}

pub(super) fn select(root: &Path, slot: &str) -> Result<()> {
    ensure!(
        slot.len() == 64 && data_encoding::HEXLOWER.decode(slot.as_bytes()).is_ok(),
        "Invalid release digest"
    );
    let tmp = tempfile::Builder::new()
        .prefix(".switch")
        .tempdir_in(root)?;
    let pending = tmp.path().join("pending");
    symlink(Path::new("releases").join(slot), &pending)?;
    fs::rename(pending, root.join("current"))?;
    fs::File::open(root)?.sync_all()?;
    Ok(())
}

pub(super) struct Service {
    unit: String,
    persistent: bool,
    socket: std::path::PathBuf,
}
impl Service {
    pub(super) fn checked(
        root: &Path,
        site: &str,
        active: &str,
        profile: &str,
        persistent: bool,
    ) -> Result<Self> {
        ensure!(
            (profile == "strict" || persistent && profile == "operator") && active != "none",
            "Managed Operator upgrades require persistent socket activation"
        );
        ensure!(
            crate::sealed::identifier(site)
                && site.len() <= 24
                && site.as_bytes()[0].is_ascii_alphanumeric()
                && root == Path::new("/opt/terra").join(site)
                && root.canonicalize()? == root,
            "Expected /opt/terra/<site> with a short instance name"
        );
        for path in root.ancestors().chain(
            [root.join("releases"), root.join("releases").join(active)]
                .iter()
                .map(|p| p.as_path()),
        ) {
            let m = fs::symlink_metadata(path)?;
            ensure!(
                m.is_dir() && m.uid() == 0 && m.mode() & 0o022 == 0,
                "Unsafe managed deployment directory"
            )
        }
        let service = Self {
            unit: format!("terra-immutable@{site}.service"),
            persistent,
            socket: if persistent {
                format!("/run/terra-{site}.sock")
            } else {
                format!("/run/terra-{site}/http.sock")
            }
            .into(),
        };
        if persistent {
            ensure!(
                std::process::Command::new("/usr/bin/systemctl")
                    .env_clear()
                    .args([
                        "--quiet",
                        "is-active",
                        &format!("terra-immutable@{site}.socket")
                    ])
                    .status()?
                    .success(),
                "Socket unit is not active"
            );
        }
        service.command("is-active")?;
        probe(&service.socket, active)?;
        Ok(service)
    }
    fn command(&self, op: &str) -> Result<()> {
        let status = std::process::Command::new("/usr/bin/systemctl")
            .env_clear()
            .args(["--no-ask-password", "--quiet", op, &self.unit])
            .status()?;
        ensure!(status.success(), "systemd {op} failed for {}", self.unit);
        Ok(())
    }
    pub(super) fn upgrade(&self, root: &Path, old: &str, next: &str) -> Result<()> {
        record(
            root,
            &json!({"previous":old,"candidate":next,"socket":self.socket}),
        )?;
        let outcome = switch(
            root,
            old,
            next,
            || {
                if self.persistent {
                    Ok(())
                } else {
                    self.command("stop")
                }
            },
            |id| {
                self.command(if self.persistent { "restart" } else { "start" })?;
                let deadline = Instant::now() + Duration::from_secs(20);
                loop {
                    if probe(&self.socket, id).is_ok() {
                        return Ok(());
                    }
                    ensure!(Instant::now() < deadline, "Readiness deadline exceeded");
                    std::thread::sleep(Duration::from_millis(250));
                }
            },
        );
        if outcome.is_ok()
            || (fs::read_link(root.join("current"))
                .is_ok_and(|p| p == Path::new("releases").join(old))
                && probe(&self.socket, old).is_ok())
        {
            clear(root)?;
        }
        outcome
    }
}
fn switch(
    root: &Path,
    old: &str,
    next: &str,
    mut stop: impl FnMut() -> Result<()>,
    mut start: impl FnMut(&str) -> Result<()>,
) -> Result<()> {
    stop()?;
    let attempt = select(root, next).and_then(|_| start(next));
    if let Err(failure) = attempt {
        let recovery = stop()
            .and_then(|_| select(root, old))
            .and_then(|_| start(old));
        match recovery {
            Ok(()) => bail!("ROLLED_BACK: {failure}; previous release {old} is ready"),
            Err(e) => bail!(
                "RECOVERY_REQUIRED: {failure}; rollback failed: {e}; inspect service and current link"
            ),
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_readiness_rolls_back_before_reporting() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let old = "a".repeat(64);
        let new = "b".repeat(64);
        select(root, &old).unwrap();
        let mut starts = Vec::new();
        let mut stops = 0;
        let err = switch(
            root,
            &old,
            &new,
            || {
                stops += 1;
                Ok(())
            },
            |id| {
                assert_eq!(
                    fs::read_link(root.join("current"))?,
                    Path::new("releases").join(id)
                );
                starts.push(id.to_owned());
                ensure!(id == old, "bad startup");
                Ok(())
            },
        )
        .unwrap_err();
        assert!(err.to_string().starts_with("ROLLED_BACK"));
        assert_eq!(stops, 2);
        assert_eq!(starts, [new, old]);
    }
    #[test]
    fn failed_stop_preserves_current_and_failed_recovery_is_explicit() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let old = "1".repeat(64);
        let new = "2".repeat(64);
        select(root, &old).unwrap();
        assert!(switch(root, &old, &new, || bail!("stop failed"), |_| panic!()).is_err());
        assert_eq!(
            fs::read_link(root.join("current")).unwrap(),
            Path::new("releases").join(&old)
        );
        let err = switch(root, &old, &new, || Ok(()), |_| bail!("bad startup")).unwrap_err();
        assert!(err.to_string().starts_with("RECOVERY_REQUIRED"));
        switch(root, &old, &new, || Ok(()), |_| Ok(())).unwrap();
        assert_eq!(
            fs::read_link(root.join("current")).unwrap(),
            Path::new("releases").join(&new)
        );
    }
}
