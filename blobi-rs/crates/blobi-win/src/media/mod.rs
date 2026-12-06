//! Media workstream: SMTC now-playing, media keys / focus, lyrics.
//! Channels: `smtc:get`, `smtc:now-playing` (event), `media:key`, `media:focus`, `lyrics:get`.

use blobi_core::{Router, SharedHost, Store};
use std::sync::Arc;

pub mod keys;
pub mod lyrics;
pub mod smtc;

pub fn register(r: &mut Router, host: SharedHost, _store: Arc<Store>) {
    smtc::register(r, host);
    keys::register(r);
    lyrics::register(r);
}
