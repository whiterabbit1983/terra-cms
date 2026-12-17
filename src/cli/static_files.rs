use super::*;
use std::path::Path;
pub(super) type Assets = BTreeMap<String, (&'static str, axum::body::Bytes)>;
fn walk(p: &Path, key: &str, total: &mut u64, files: &mut Assets, components: bool) -> Result<()> {
    ensure!(!p.is_symlink() && key.len() < 1024, "Unsafe asset path");
    if !p.try_exists()? {
        return Ok(());
    }
    for entry in std::fs::read_dir(p)? {
        let file = entry?.path();
        let leaf = file.file_name().unwrap().to_str().context("Asset name")?;
        ensure!(!file.is_symlink(), "Asset symlink");
        if leaf.starts_with('.') {
            continue;
        }
        ensure!(
            leaf.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
            "Use ASCII asset names"
        );
        let url = format!("{key}/{leaf}");
        if file.is_dir() {
            walk(&file, &url, total, files, components)?;
            continue;
        }
        if components && !matches!(leaf, "style.css" | "script.js") {
            continue;
        }
        let mime = match file.extension().and_then(|v| v.to_str()) {
            Some("js" | "mjs") => "text/javascript; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            Some("svg") => "image/svg+xml",
            Some("gif") => "image/gif",
            Some("avif") => "image/avif",
            Some("ico") => "image/x-icon",
            Some("woff") => "font/woff",
            Some("woff2") => "font/woff2",
            _ => bail!("Unsupported public asset: {url}"),
        };
        ensure!(
            file.is_file() && file.metadata()?.len() <= 16 * 1024 * 1024,
            "Oversized or special file"
        );
        let data = std::fs::read(file)?;
        *total += data.len() as u64;
        ensure!(
            *total <= 64 * 1024 * 1024 && files.len() < 10000,
            "Asset budget exceeded"
        );
        ensure!(
            files.insert(url, (mime, data.into())).is_none(),
            "Duplicate asset"
        );
    }
    Ok(())
}
pub(super) fn load(root: &Path) -> Result<Assets> {
    let mut files = Assets::new();
    let mut size = 0;
    walk(
        &root.join("assets"),
        "/assets",
        &mut size,
        &mut files,
        false,
    )?;
    walk(
        &root.join("components"),
        "/assets/components",
        &mut size,
        &mut files,
        true,
    )?;
    Ok(files)
}
pub(super) fn shop(files: &mut Assets) -> Result<()> {
    use axum::body::Bytes;
    ensure!(
        files
            .insert(
                "/assets/terra-shop.js".into(),
                (
                    "text/javascript; charset=utf-8",
                    Bytes::from_static(include_bytes!("../../resources/js/public/commerce.js"))
                )
            )
            .is_none(),
        "Reserved shop script"
    );
    files.insert(
        "/shop".into(),
        (
            "text/html; charset=utf-8",
            Bytes::from_static(include_bytes!("../../resources/views/shop.html")),
        ),
    );
    Ok(())
}
pub(super) fn preview(root: &Path) -> Result<Assets> {
    let mut files = load(root)?;
    if let Some(inv) = build::inventory(root)? {
        shop(&mut files)?;
        let items:Vec<_>=inv.items.iter().map(|p|json!({"sku":p.sku,"title":p.title,"price_minor":p.price_minor,"available":p.initial_stock>0})).collect();
        files.insert(
            "/api/catalog".into(),
            (
                "application/json",
                serde_json::to_vec(&json!({"preview":true,"currency":inv.currency,"items":items}))?
                    .into(),
            ),
        );
    }
    Ok(files)
}
