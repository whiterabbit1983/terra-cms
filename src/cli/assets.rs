use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::path::Path;
async fn bytes(api: &http::Api, id: &V) -> Result<Vec<u8>> {
    let mut r = api
        .client
        .get(format!("{}/media/{id}", api.url))
        .send()
        .await?;
    ensure!(r.status() == 200, "Media unavailable");
    let mut data = vec![];
    while let Some(chunk) = r.chunk().await? {
        ensure!(data.len() + chunk.len() <= 16_000_000, "Media too large");
        data.extend_from_slice(&chunk)
    }
    Ok(data)
}
pub(super) fn sha(data: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(ring::digest::digest(&ring::digest::SHA256, data).as_ref())
}
pub(super) async fn run(api: &mut http::Api, n: &str, mut a: V) -> Result<V> {
    if n == "files.list" {
        a["action"] = json!("list");
        return api.post("files", a).await;
    }
    if matches!(n, "media.list" | "media.pull") {
        let directory = pages::remove(&mut a, "directory");
        a["action"] = json!("media_page");
        let mut data = api.post("action", a).await?;
        if let Some(dir) = directory.as_str() {
            let p = Path::new(dir);
            std::fs::create_dir(p)?;
            for item in data["items"].as_array_mut().context("Media list")? {
                let buf = bytes(api, &item["id"]).await?;
                ensure!(item["size"] == buf.len(), "Media changed");
                let ext = match item["mime"].as_str() {
                    Some("image/png") => "png",
                    Some("image/jpeg") => "jpg",
                    Some("image/gif") => "gif",
                    Some("image/webp") => "webp",
                    _ => "bin",
                };
                let file = format!("{}.{ext}", item["id"].as_u64().context("Media ID")?);
                crate::installation::private_file(p.join(&file).to_str().context("Path")?, &buf)?;
                item["file"] = json!(file);
                item["sha256"] = json!(sha(&buf));
            }
            crate::installation::private_file(
                p.join("manifest.json").to_str().context("Path")?,
                data.to_string().as_bytes(),
            )?;
        }
        return Ok(data);
    }
    let file = pages::remove(&mut a, "file");
    let path = Path::new(file.as_str().context("File required")?);
    let mut buf = vec![];
    std::fs::File::open(path)?
        .take(16_000_001)
        .read_to_end(&mut buf)?;
    ensure!((1..=16_000_000).contains(&buf.len()), "Invalid length");
    if n == "media.sync" && bytes(api, &a["id"]).await? == buf {
        return Ok(json!({"changed":false}));
    }
    a["data"] = json!(STANDARD.encode(buf));
    let route = match n {
        "media.replace" | "media.sync" => {
            a["action"] = json!("replace");
            "media"
        }
        "files.upload" => {
            a["action"] = json!("upload");
            "files"
        }
        "download.upload" | "media.upload" => {
            a["name"] = json!(
                path.file_name()
                    .and_then(|v| v.to_str())
                    .context("Filename")?
            );
            a["action"] = json!("upload");
            if n == "download.upload" {
                "downloads"
            } else {
                "action"
            }
        }
        _ => bail!("Unknown upload"),
    };
    api.post(route, a).await
}
