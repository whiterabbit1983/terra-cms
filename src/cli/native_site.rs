//! Opt-in compilation in a trusted, operator-specified Cargo checkout.
use super::*;
mod policy;
use crate::sealed::{Embedded, Release};
use data_encoding::BASE64;
use std::{io::Write, path::Path, process::Command};

pub(super) fn compile(source: &Path, project: &Path, data: &mut Release) -> Result<Vec<u8>> {
    let source = source.canonicalize()?;
    ensure!(
        !source.starts_with(project)
            && source.join("src/runtime/native.rs").is_file()
            && source.join("Cargo.lock").is_file(),
        "Provide a trusted Terra checkout outside the project"
    );
    // Cargo unlocks target/ before we read its output. Serialize Terra builds
    // until the executable is captured. Don't lock Cargo.toml on Windows:
    // Windows file locks also prevent Cargo from reading the manifest.
    let target = source.join("target");
    std::fs::create_dir_all(&target)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(target.join(".terra-native.lock"))?;
    lock.try_lock()
        .context("Another native build is using this checkout")?;
    let mut blob = tempfile::NamedTempFile::new()?;
    blob.write_all(b"TERRA-STATIC-01")?;
    let mut sizes = Vec::new();
    for r in data.resources.values_mut() {
        let raw = BASE64.decode(r.body.as_bytes())?;
        sizes.push(raw.len());
        blob.write_all(&raw)?;
        r.body.clear();
    }
    blob.flush()?;
    let asset = blob.path().canonicalize()?;
    let features = if data.profile == "operator" {
        "native-operator"
    } else {
        "native-site"
    };
    let mut validators = tempfile::Builder::new().suffix(".rs").tempfile()?;
    validators.write_all(policy::generate(&data.features)?.as_bytes())?;
    validators.flush()?;
    let result = Command::new("cargo")
        .current_dir(&source)
        .env("TERRA_NATIVE_ASSETS", &asset)
        .env("TERRA_NATIVE_POLICY", validators.path().canonicalize()?)
        .args([
            "build",
            "--offline",
            "--locked",
            "--release",
            "-j2",
            "--bin",
            "terra-native",
            "--features",
            features,
            "--message-format=json-render-diagnostics",
        ])
        .output()
        .context("Native builds require Cargo on the trusted build host")?;
    ensure!(
        result.status.success(),
        "Native compilation failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let executable = result
        .stdout
        .split(|b| *b == b'\n')
        .filter_map(|line| serde_json::from_slice::<V>(line).ok())
        .find(|e| e["reason"] == "compiler-artifact" && e["target"]["name"] == "terra-native")
        .context("Missing native binary")?;
    let bytes = std::fs::read(string(&executable, "executable")?)?;
    let raw = std::fs::read(asset)?;
    let offset = bytes
        .windows(15)
        .enumerate()
        .find_map(|(i, w)| (w == b"TERRA-STATIC-01" && bytes[i..].starts_with(&raw)).then_some(i))
        .context("Compiled assets do not match this site")?;
    data.embedded = Some(Embedded { offset, sizes });
    Ok(bytes)
}
