//! A Mach-O code signature covers its file layout. Keep that file intact.
//! The logical Terra stream is the executable followed by the sealed resource.
use super::{MAGIC, MAX};
use anyhow::{Result, ensure};
use std::{fs, io::Read, path::Path};

pub const PLIST: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>terra</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSBackgroundOnly</key><true/>
</dict></plist>
"#;

pub fn machine(raw: &[u8]) -> Option<u32> {
    if raw.len() < 32 || !raw.starts_with(&[0xcf, 0xfa, 0xed, 0xfe]) {
        return None;
    }
    let word = |i: usize| u32::from_le_bytes(raw[i..i + 4].try_into().unwrap());
    if word(12) != 2 || word(16) == 0 || word(20) as usize > raw.len() - 32 {
        return None;
    }
    Some(word(4))
}

fn layout(path: &Path, names: &[&str]) -> Result<()> {
    ensure!(
        path.symlink_metadata()?.is_dir(),
        "Expected a real bundle directory"
    );
    let mut count = 0;
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        ensure!(
            names.iter().any(|name| entry.file_name() == *name),
            "Unexpected bundle entry"
        );
        count += 1;
    }
    ensure!(count == names.len(), "Incomplete bundle");
    Ok(())
}
fn append(bytes: &mut Vec<u8>, path: &Path) -> Result<()> {
    let meta = path.symlink_metadata()?;
    let limit = MAX - bytes.len() as u64;
    ensure!(meta.is_file() && meta.len() <= limit, "Invalid bundle file");
    fs::File::open(path)?.take(limit + 1).read_to_end(bytes)?;
    ensure!(bytes.len() as u64 <= MAX, "Oversized application");
    Ok(())
}
pub fn read(root: &Path) -> Result<Vec<u8>> {
    layout(root, &["Contents"])?;
    let dir = root.join("Contents");
    layout(&dir, &["Info.plist", "MacOS", "Resources"])?;
    layout(&dir.join("MacOS"), &["terra"])?;
    layout(&dir.join("Resources"), &["site.terra"])?;
    let mut bytes = Vec::new();
    append(&mut bytes, &dir.join("Info.plist"))?;
    ensure!(bytes == PLIST, "Invalid launch metadata");
    bytes.clear();
    append(&mut bytes, &dir.join("MacOS/terra"))?;
    ensure!(
        matches!(machine(&bytes), Some(0x01000007 | 0x0100000c)),
        "Expected thin Mach-O executable"
    );
    let split = bytes.len();
    append(&mut bytes, &dir.join("Resources/site.terra"))?;
    let resource = &bytes[split..];
    let trailer = MAGIC.len() + 8 + 64;
    ensure!(resource.len() >= trailer, "Truncated resource");
    let end = resource.len() - MAGIC.len();
    ensure!(
        u64::from_le_bytes(resource[end - 8..end].try_into()?) == (resource.len() - trailer) as u64,
        "Incorrect bundle boundary"
    );
    Ok(bytes)
}

#[cfg(test)]
#[test]
fn bundle_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let contents = root.join("Contents");
    fs::create_dir_all(contents.join("MacOS")).unwrap();
    fs::create_dir(contents.join("Resources")).unwrap();
    fs::write(contents.join("Info.plist"), PLIST).unwrap();
    let mut raw = [0u8; 40];
    raw[..4].copy_from_slice(&[0xcf, 0xfa, 0xed, 0xfe]);
    raw[4..8].copy_from_slice(&0x0100000cu32.to_le_bytes());
    raw[12] = 2;
    raw[16] = 1;
    raw[20] = 8;
    let exe = contents.join("MacOS/terra");
    let resource = contents.join("Resources/site.terra");
    fs::write(&exe, raw).unwrap();
    fs::write(&resource, [0; 88]).unwrap();
    assert_eq!(read(root).unwrap().len(), 128);
    fs::write(&resource, [0; 89]).unwrap();
    assert!(read(root).is_err());
    fs::write(&resource, [0; 88]).unwrap();
    fs::write(contents.join("extra"), []).unwrap();
    assert!(read(root).is_err());
    fs::remove_file(contents.join("extra")).unwrap();
    fs::remove_file(&exe).unwrap();
    std::os::unix::fs::symlink(&resource, exe).unwrap();
    assert!(read(root).is_err());
}
