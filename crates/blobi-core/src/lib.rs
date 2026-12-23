//! blobi-core: the contract every other crate builds on.
//!
//! * [`Router`]: channel name -> async handler. Channel names and payloads are
//!   identical to the Electron app's IPC (`store:get`, `agents:update`, ...), so
//!   the React UI runs unchanged on `window.bridge`.
//! * [`Host`]: what a service may ask of the shell (emit events, find the data
//!   dir) without depending on Tauri.
//! * [`Store`]: `desknotch-store.json`, byte-compatible with the Electron app.

pub mod host;
#[cfg(windows)]
pub mod job;
pub mod paths;
pub mod router;
pub mod store;

pub use host::{Host, SharedHost};
pub use router::{Args, Caller, Router};
pub use serde_json::{json, Value};
pub use store::Store;

/// Convenience: every service crate exposes `pub fn register(r: &mut Router, host: SharedHost, store: std::sync::Arc<Store>)`.
pub type Result<T> = std::result::Result<T, String>;

/// Read argument `i` as a typed value, `null`/missing -> `None`.
pub fn arg<T: serde::de::DeserializeOwned>(args: &Args, i: usize) -> Option<T> {
    args.get(i)
        .and_then(|v| serde_json::from_value(v.clone()).ok())
}
