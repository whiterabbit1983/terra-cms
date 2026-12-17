//! No management modules are in this crate's module tree.
mod core;
mod server;
const PROFILE: &str = "strict";
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    server::run().await
}
