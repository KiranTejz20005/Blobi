//! blobi-services. Each submodule owns one workstream and exposes `register`.
use blobi_core::{Router, SharedHost, Store};
use std::sync::Arc;

pub mod agents;
pub mod data;
pub mod feeds;
mod rt;

pub use rt::set_runtime;

pub fn register(r: &mut Router, host: SharedHost, store: Arc<Store>) {
    agents::register(r, host.clone(), store.clone());
    data::register(r, host.clone(), store.clone());
    feeds::register(r, host.clone(), store.clone());
}
