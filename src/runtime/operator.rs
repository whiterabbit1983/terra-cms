//! Operator entry point, standalone from the development executable.
mod core;
mod server;
const PROFILE: &str = "operator";
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    server::run().await
}
