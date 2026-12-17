//! The only shared release contract. No site source, database credentials or code loaders.
use anyhow::{Context, Result, ensure};
use data_encoding::HEXLOWER;
use ring::{digest, signature};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[cfg(any(target_os = "macos", all(test, not(windows))))]
#[path = "macos.rs"]
pub mod macos;
pub const MAGIC: &[u8; 16] = b"TERRA-SEALED-v01";
pub const MAX: u64 = 128 * 1024 * 1024;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Product {
    pub sku: String,
    pub title: String,
    pub price_minor: i64,
    pub initial_stock: i64,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Inventory {
    pub currency: String,
    pub items: Vec<Product>,
}
impl Inventory {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            matches!(
                self.currency.as_str(),
                "RUB" | "EUR" | "USD" | "GBP" | "CNY"
            ),
            "Unsupported currency"
        );
        ensure!(
            (1..=1000).contains(&self.items.len()),
            "Expected 1..1000 products"
        );
        let mut ids = std::collections::BTreeSet::new();
        for p in &self.items {
            ensure!(
                identifier(&p.sku)
                    && ids.insert(&p.sku)
                    && !p.title.trim().is_empty()
                    && p.title.len() <= 256
                    && !p.title.chars().any(char::is_control)
                    && (1..=1_000_000_000).contains(&p.price_minor)
                    && (0..=1_000_000_000).contains(&p.initial_stock),
                "Invalid or duplicate product"
            );
        }
        Ok(())
    }
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub mime: String,
    pub body: String,
}
#[derive(Deserialize, Serialize, Default)]
#[serde(deny_unknown_fields)]
#[serde(default)]
pub struct Features {
    pub uploads: bool,
    pub gallery: bool,
    pub mail: bool,
    pub stripe: bool,
    pub refunds: bool,
    pub models: BTreeMap<String, Model>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub fields: BTreeMap<String, Field>,
    #[serde(default)]
    pub view: Vec<Column>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub kind: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Column {
    pub field: String,
    pub tag: String,
}
impl Features {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.models.len() <= 32, "Too many models");
        for (name, model) in &self.models {
            ensure!(
                identifier(name)
                    && (1..=32).contains(&model.fields.len())
                    && model.view.len() <= 32,
                "Invalid record model"
            );
            for (key, field) in &model.fields {
                ensure!(
                    identifier(key)
                        && match field.kind.as_str() {
                            "text" | "integer" | "boolean" => field.options.is_empty(),
                            "choice" =>
                                (1..=32).contains(&field.options.len())
                                    && field.options.iter().all(|s| !s.trim().is_empty()
                                        && s.len() <= 128
                                        && !s.chars().any(char::is_control)),
                            _ => false,
                        },
                    "Invalid record field: {name}.{key}"
                );
            }
            for col in &model.view {
                ensure!(
                    model.fields.contains_key(&col.field)
                        && matches!(
                            col.tag.as_str(),
                            "h2" | "h3" | "p" | "strong" | "span" | "small"
                        ),
                    "Invalid public view column"
                );
            }
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Embedded {
    pub offset: usize,
    pub sizes: Vec<usize>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedded: Option<Embedded>,
    pub format: u32,
    pub profile: String,
    pub site: String,
    pub sequence: u64,
    pub runtime: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub state_schema: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub forms: BTreeMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inventory: Option<Inventory>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub members: bool,
    #[serde(default)]
    pub features: Features,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub discussions: std::collections::BTreeSet<u32>,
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
            (self.profile == "operator" || self.state_schema.is_empty())
                && self.state_schema.len() <= 1024
                && self
                    .state_schema
                    .iter()
                    .all(|s| s.len() == 64 && HEXLOWER.decode(s.as_bytes()).is_ok()),
            "Invalid state schema"
        );
        ensure!(
            self.forms.is_empty() || self.profile == "operator" && self.forms.len() <= 64,
            "Invalid form profile"
        );
        ensure!(
            !self.members || self.profile == "operator",
            "Member accounts require Operator"
        );
        ensure!(
            self.members
                || (!self.features.gallery
                    && !self.features.uploads
                    && !self.features.mail
                    && self.discussions.is_empty()),
            "Uploads and comments require invited accounts"
        );
        self.features.validate()?;
        ensure!(
            !self.features.refunds || self.features.stripe,
            "Full refunds require Stripe checkout"
        );
        ensure!(
            !self.features.stripe || self.members && self.inventory.is_some(),
            "Checkout needs inventory and member accounts"
        );
        ensure!(
            self.features.models.is_empty() || self.profile == "operator",
            "Records require Operator"
        );
        if let Some(inv) = &self.inventory {
            ensure!(
                self.profile == "operator",
                "Dynamic inventory requires Operator"
            );
            inv.validate()?;
        }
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
    if let Some(blob) = &data.embedded {
        let prefix = &bytes[..start];
        ensure!(
            blob.sizes.len() == data.resources.len()
                && data.resources.values().all(|r| r.body.is_empty()),
            "Invalid compiled resource manifest"
        );
        let length = blob
            .sizes
            .iter()
            .try_fold(15usize, |sum, n| sum.checked_add(*n))
            .context("Invalid resource lengths")?;
        ensure!(
            prefix
                .get(blob.offset..)
                .is_some_and(|s| s.starts_with(b"TERRA-STATIC-01") && length <= s.len()),
            "Invalid embedded resources"
        );
    }
    data.validate()?;
    Ok(data)
}
