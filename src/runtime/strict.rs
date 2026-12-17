//! No management modules are in this crate's module tree.
mod core;
async fn extend(
    routes: axum::Router,
    _: &str,
    _: std::collections::BTreeMap<String, serde_json::Value>,
    _: Option<core::Inventory>,
    _: bool,
) -> anyhow::Result<axum::Router> {
    Ok(routes)
}
mod server;
const PROFILE: &str = "strict";
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    server::run().await
}
