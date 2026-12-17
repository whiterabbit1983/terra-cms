//! The only shared release contract. No site source, database credentials or code loaders.
use anyhow::{Context, Result, ensure};
use data_encoding::HEXLOWER;
use ring::{digest, signature};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAGIC: &[u8; 16] = b"TERRA-SEALED-v01";
pub const MAX: u64 = 128 * 1024 * 1024;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub mime: String,
    pub body: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub format: u32,
    pub profile: String,
    pub site: String,
    pub sequence: u64,
    pub runtime: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub forms: BTreeMap<String, serde_json::Value>,
    pub resources: BTreeMap<String, Resource>,
}
pub fn hash(raw: &[u8]) -> String {
    HEXLOWER.encode(digest::digest(&digest::SHA256, raw).as_ref())
}
pub fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
pub fn valid_path(path: &str) -> bool {
    path.len() <= 2048
        && path.starts_with('/')
        && !path.contains("//")
        && !path.chars().any(|c| c.is_control())
        && !path.contains('%')
        && !path.contains(['\\', '?', '#', '\0'])
        && !path.split('/').any(|p| p.starts_with('.'))
        && !matches!(
            path.split('/').nth(1),
            Some("admin" | "office" | "account" | "_terra" | "api" | "healthz")
        )
}
impl Release {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == 1
                && identifier(&self.site)
                && self.sequence > 0
                && matches!(self.profile.as_str(), "strict" | "operator"),
            "Invalid release identity"
        );
        ensure!(
            self.forms.is_empty() || self.profile == "operator" && self.forms.len() <= 64,
            "Invalid form profile"
        );
        ensure!(self.resources.contains_key("/"), "Home page required");
        for (path, r) in &self.resources {
            ensure!(valid_path(path), "Invalid or reserved route: {path}");
            ensure!(
                matches!(
                    r.mime.as_str(),
                    "text/html; charset=utf-8"
                        | "text/plain; charset=utf-8"
                        | "text/css; charset=utf-8"
                        | "text/javascript; charset=utf-8"
                        | "application/json"
                        | "application/xml; charset=utf-8"
                        | "image/png"
                        | "image/jpeg"
                        | "image/webp"
                        | "image/gif"
                        | "image/avif"
                        | "image/x-icon"
                        | "font/woff"
                        | "font/woff2"
                        | "image/svg+xml"
                ),
                "Invalid media type"
            );
            data_encoding::BASE64.decode(r.body.as_bytes())?;
        }
        Ok(())
    }
}
/// Layout: runtime | JSON | Ed25519(JSON) | JSON length LE | magic.
/// The signed JSON pins the exact runtime prefix. Trust comes from outside this file.
pub fn verify(bytes: &[u8], key: &[u8], site: &str) -> Result<Release> {
    ensure!(
        bytes.len() as u64 <= MAX && bytes.ends_with(MAGIC),
        "Expected a signed Terra application"
    );
    let end = bytes
        .len()
        .checked_sub(MAGIC.len() + 8)
        .context("Truncated release")?;
    let len = usize::try_from(u64::from_le_bytes(bytes[end..end + 8].try_into()?))?;
    let sig = end.checked_sub(64).context("Truncated signature")?;
    let start = sig.checked_sub(len).context("Truncated payload")?;
    let payload = &bytes[start..sig];
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(payload, &bytes[sig..end])
        .map_err(|_| anyhow::anyhow!("Untrusted release"))?;
    let data: Release = serde_json::from_slice(payload)?;
    ensure!(
        data.site == site && data.runtime == hash(&bytes[..start]),
        "Site or runtime mismatch"
    );
    data.validate()?;
    Ok(data)
}
