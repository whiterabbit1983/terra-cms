use super::*;
use std::{fs, path::Path};
fn slot(k: &str) -> Result<String> {
    ensure!(
        (1..=64).contains(&k.len())
            && k.as_bytes()[0].is_ascii_alphanumeric()
            && k.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && k != "none",
        "Invalid label"
    );
    Ok(format!("terra-{k}"))
}
fn active(p: &Path) -> Result<String> {
    if !p.is_symlink() {
        ensure!(!p.try_exists()?, "Unmanaged file");
        return Ok("none".into());
    }
    let file = fs::read_link(p)?;
    let label = file
        .to_str()
        .and_then(|s| s.strip_prefix("terra-"))
        .context("Unmanaged symlink")?;
    slot(label)?;
    Ok(label.to_owned())
}
pub(super) async fn run(n: &str, a: &V) -> Result<V> {
    let root = Path::new(string(a, "directory")?);
    ensure!(
        root.is_dir() && !root.is_symlink(),
        "Invalid release directory"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            root.metadata()?.permissions().mode() & 0o022 == 0,
            "Insecure release directory"
        )
    }
    let lock = root.join(".release.lock");
    ensure!(!lock.is_symlink(), "Unexpected link");
    let lock = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(lock)?;
    lock.try_lock()?;
    let link = root.join("current");
    let now = active(&link)?;
    if n == "upgrade.status" {
        let mut slots = vec![];
        for f in fs::read_dir(root)? {
            let f = f?;
            if f.file_type()?.is_file()
                && let Some(label) = f
                    .file_name()
                    .to_str()
                    .and_then(|k| k.strip_prefix("terra-"))
            {
                slots.push(label.to_owned())
            }
        }
        slots.sort();
        return Ok(json!({"active":now,"slots":slots}));
    }
    let name = slot(string(a, "label")?)?;
    let dest = root.join(&name);
    let dir = tempfile::tempdir_in(root)?;
    let temp = dir.path().join("candidate");
    if n == "upgrade.stage" {
        let src = Path::new(string(a, "binary")?);
        ensure!(src.is_file() && !src.is_symlink(), "Invalid binary");
        fs::copy(src, &temp)?;
        ensure!(
            a["sha256"] == backup::checksum(&temp)?,
            "Binary checksum mismatch"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&temp, fs::Permissions::from_mode(0o555))?
        }
        fs::hard_link(temp, dest)?;
    } else {
        ensure!(
            a["stopped"] == true && a["expect"] == now,
            "Stop writer and verify active slot"
        );
        backup::verify(Path::new(string(a, "backup")?)).await?;
        ensure!(
            a["sha256"] == backup::checksum(&dest)?,
            "Binary checksum mismatch"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            ensure!(
                dest.metadata()?.permissions().mode() & 0o111 != 0,
                "Not executable"
            );
            std::os::unix::fs::symlink(&name, &temp)?;
        }
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(&name, &temp)?;
        fs::rename(temp, &link)?;
    }
    Ok(json!({"active":active(&link)?,"sha256":a["sha256"]}))
}
