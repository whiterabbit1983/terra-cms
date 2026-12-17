use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::path::Path;
pub(super) fn run(a: &V) -> Result<V> {
    let key = scan::read(Path::new(string(a, "key")?))?;
    let pem = key
        .trim()
        .strip_prefix("-----BEGIN PRIVATE KEY-----")
        .and_then(|v| v.strip_suffix("-----END PRIVATE KEY-----"))
        .context("Expected PKCS8 PEM")?;
    let der = STANDARD.decode(pem.split_whitespace().collect::<String>())?;
    let pair = Ed25519KeyPair::from_pkcs8_maybe_unchecked(&der)
        .map_err(|_| anyhow::anyhow!("Expected Ed25519 key"))?;
    let paths = a["packages"].as_array().context("Packages")?;
    ensure!((1..=64).contains(&paths.len()), "Select 1..64 packages");
    let mut packages = Vec::new();
    let mut size = 0;
    for v in paths {
        let raw = scan::read(Path::new(v.as_str().context("Package filename")?))?;
        size += raw.len();
        ensure!(
            raw.len() <= 1_500_000 && size <= 8_000_000,
            "Catalog size exceeded"
        );
        serde_json::from_str::<V>(&raw)?;
        packages.push(raw)
    }
    let now = crate::site::now();
    let payload =
        json!({"format":"terra-catalog-v1","issued":now,"expires":now+86400,"packages":packages})
            .to_string();
    let signature = STANDARD.encode(pair.sign(payload.as_bytes()).as_ref());
    let raw = json!({"payload":payload,"signature":signature}).to_string();
    ensure!(raw.len() <= 8_000_000, "Envelope exceeds 8 MB");
    project::write(Path::new(string(a, "output")?), &raw)?;
    Ok(json!({"public_key":STANDARD.encode(pair.public_key().as_ref())}))
}
