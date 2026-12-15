//! A single operator-pinned repository; never follow URLs supplied in a package.
use super::{Package, Result, Version, decode};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;
use std::{env, time::Duration};

const MAX: usize = 8_000_000;
static DOWNLOAD: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    payload: String,
    signature: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    format: String,
    issued: u64,
    expires: u64,
    packages: Vec<String>,
}

fn verify(raw: &[u8], key: &[u8], now: u64) -> Result<Vec<(String, Package)>> {
    let envelope: Envelope =
        serde_json::from_slice(raw).map_err(|_| "Invalid repository envelope")?;
    let signature = STANDARD
        .decode(envelope.signature)
        .map_err(|_| "Invalid signature format")?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(envelope.payload.as_bytes(), &signature)
        .map_err(|_| "Repository signature invalid")?;
    let catalog: Catalog =
        serde_json::from_str(&envelope.payload).map_err(|_| "Invalid signed catalog")?;
    if catalog.format != "terra-catalog-v1"
        || catalog.issued > now
        || catalog.expires <= now
        || catalog.expires - catalog.issued > 7 * 86400
        || catalog.packages.len() > 64
    {
        return Err("Invalid or expired repository");
    }
    let mut files = vec![];
    let mut seen = std::collections::HashSet::new();
    for file in catalog.packages {
        if file.len() > 1_500_000 {
            return Err("Catalog file too large");
        }
        let package = decode(&file)?;
        Version::parse(&package.version).map_err(|_| "Catalog requires semantic versions")?;
        if !seen.insert((package.name.clone(), package.version.clone())) {
            return Err("Duplicate repository package");
        }
        files.push((crate::store::digest(&file), package))
    }
    Ok(files)
}

pub(super) async fn fetch() -> Result<Vec<(String, Package)>> {
    let _guard = DOWNLOAD.try_lock().map_err(|_| "Repository busy")?;
    let key = env::var("TERRA_REPOSITORY_KEY")
        .ok()
        .and_then(|k| STANDARD.decode(k).ok())
        .filter(|k| k.len() == 32)
        .ok_or("Missing Ed25519 public key")?;
    let url = env::var("TERRA_REPOSITORY_URL")
        .ok()
        .and_then(|s| reqwest::Url::parse(&s).ok())
        .ok_or("Invalid repository URL")?;
    if !(url.scheme() == "https" || url.scheme() == "http" && url.host_str() == Some("127.0.0.1"))
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Repository requires HTTPS");
    }
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| "Repository client unavailable")?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|_| "Repository unavailable")?;
    if response.status() != reqwest::StatusCode::OK {
        return Err("Repository unavailable");
    }
    let mut data = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Repository download failed")?
    {
        if data.len() + chunk.len() > MAX {
            return Err("Repository too large");
        }
        data.extend_from_slice(&chunk)
    }
    verify(&data, &key, crate::site::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    #[test]
    fn rejects_tampering_expiry_and_wrong_keys() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let payload = r#"{"format":"terra-catalog-v1","issued":20,"expires":40,"packages":[]}"#;
        let message=serde_json::json!({"payload":payload,"signature":STANDARD.encode(key.sign(payload.as_bytes()))}).to_string();
        let run = |s: &str, t| verify(s.as_bytes(), key.public_key().as_ref(), t);
        assert!(run(&message, 20).is_ok());
        assert!(run(&message, 19).is_err());
        assert!(run(&message, 40).is_err());
        assert!(run(&message.replace("terra-catalog-v1", "terra-catalog-v2"), 25).is_err());
        assert!(verify(message.as_bytes(), &[9; 32], 25).is_err());
    }
}
