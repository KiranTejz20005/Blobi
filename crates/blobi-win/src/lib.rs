//! blobi-win. Each submodule owns one workstream and exposes `register`.
use blobi_core::{Router, SharedHost, Store};
use std::sync::Arc;

pub mod desk;
pub mod media;
pub mod telemetry;

pub fn register(r: &mut Router, host: SharedHost, store: Arc<Store>) {
    telemetry::register(r, host.clone(), store.clone());
    media::register(r, host.clone(), store.clone());
    desk::register(r, host.clone(), store.clone());
}
