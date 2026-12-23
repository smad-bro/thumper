#![forbid(unsafe_code)]
//! Shared domain logic is independent of the Cloudflare runtime.
pub mod agents;
pub mod baseline;
pub mod health;
pub mod oauth;
pub mod protocol;
pub mod reports;
#[cfg(target_arch = "wasm32")]
mod runtime;
pub mod sharing;
pub mod ui;
pub mod vault;
