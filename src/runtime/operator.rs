//! Operator entry point, standalone from the development executable.
mod access;
#[path = "../form_contract.rs"]
mod contract;
mod core;
mod office;
mod record_policy;
use office::extend;
mod server;
const PROFILE: &str = "operator";
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    server::run(None).await
}
