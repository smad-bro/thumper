#![forbid(unsafe_code)]
//! Shared domain logic is independent of the Cloudflare runtime.
pub mod health;
pub mod protocol;
#[cfg(target_arch = "wasm32")]
mod runtime;
pub mod ui;
pub mod vault;
