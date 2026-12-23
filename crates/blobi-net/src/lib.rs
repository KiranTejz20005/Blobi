//! blobi-net. Each submodule owns one workstream and exposes `register`.
use blobi_core::{Router, SharedHost, Store};
use std::sync::Arc;

pub mod phone;
pub mod pipe;
pub mod tunnel;

pub fn register(r: &mut Router, host: SharedHost, store: Arc<Store>) {
    phone::register(r, host.clone(), store.clone());
    tunnel::register(r, host.clone(), store.clone());
    pipe::register(r, host.clone(), store.clone());
}
