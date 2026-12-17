use super::*;
use std::{fs, path::Path};
pub(super) fn run(a: &V) -> Result<V> {
    let binary = env::current_exe()?.canonicalize()?;
    let hash = backup::checksum(&binary)?;
    ensure!(
        a["sha256"].is_null() || a["sha256"] == hash,
        "Checksum mismatch"
    );
    let dir = Path::new(string(a, "directory")?);
    project::mkdir(dir)?;
    let dest = dir.join(format!("terra{}", env::consts::EXE_SUFFIX));
    let temp = tempfile::tempdir_in(dir)?;
    let file = temp.path().join("terra");
    fs::copy(&binary, &file)?;
    ensure!(backup::checksum(&file)? == hash, "Copy checksum mismatch");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
    }
    fs::hard_link(file, &dest)?;
    Ok(json!({"path":dest.canonicalize()?,"sha256":hash,"version":env!("CARGO_PKG_VERSION")}))
}
