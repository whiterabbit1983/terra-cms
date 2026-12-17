//! Optional trusted build-host target. The asset blob is data, never Rust source.
mod core;
mod server;
pub static ASSETS: &[u8] = include_bytes!(env!("TERRA_NATIVE_ASSETS"));
#[cfg(feature = "native-operator")]
mod access;
#[cfg(feature = "native-operator")]
mod record_policy {
    include!(env!("TERRA_NATIVE_POLICY"));
}
#[cfg(feature = "native-operator")]
#[path = "../form_contract.rs"]
mod contract;
#[cfg(feature = "native-operator")]
mod office;
#[cfg(feature = "native-operator")]
use office::extend;
#[cfg(feature = "native-operator")]
const PROFILE: &str = "operator";
#[cfg(not(feature = "native-operator"))]
const PROFILE: &str = "strict";
#[cfg(not(feature = "native-operator"))]
async fn extend(routes: axum::Router, _: &mut core::Release) -> anyhow::Result<axum::Router> {
    Ok(routes)
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    server::run(Some(ASSETS)).await
}
