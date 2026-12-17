//! Operator entry point, standalone from the development executable.
mod core;
mod office;
use office::extend;
mod server;
const PROFILE: &str = "operator";
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    server::run().await
}
