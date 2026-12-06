//! blobi-services: see blobi-rs plan. Filled in by its workstream; `register` wires its IPC channels.
use blobi_core::{Router, SharedHost, Store};
use std::sync::Arc;

pub fn register(_router: &mut Router, _host: SharedHost, _store: Arc<Store>) {}
