//! No management modules are in this crate's module tree.
mod core;
async fn extend(routes: axum::Router, _: &mut core::Release) -> anyhow::Result<axum::Router> {
    Ok(routes)
}
mod server;
const PROFILE: &str = "strict";
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    server::run(None).await
}
