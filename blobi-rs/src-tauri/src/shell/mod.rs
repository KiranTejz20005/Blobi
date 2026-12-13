//! Windows, tray, hotkeys, fullscreen tuck: owned by the "Shell & windows" workstream.
//!
//! One process-wide [`Shell`] holds what `main.ts` kept in module scope (notch windows, their
//! reported hit rectangles, the hidden flag, ...). Modules mirror the TypeScript files:
//! `display`/`notch` (main.ts, display.ts), `fullscreen`, `visibility` (notchVisibility.ts),
//! `tray`, `shortcut`, `textscale`, `settings_window`, `companion*`, `updater`, `app_ipc`
//! (ipc/settings.ts, photo.ts, system.ts glass channels).
pub mod app_ipc;
pub mod companion;
pub mod companion_store;
pub mod display;
pub mod fullscreen;
pub mod native;
pub mod notch;
pub mod settings_window;
pub mod shortcut;
pub mod textscale;
pub mod tray;
pub mod updater;
pub mod visibility;
pub mod win;

use blobi_core::{Router, SharedHost, Store, Value};
use parking_lot::Mutex;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::{Arc, OnceLock};
use tauri::AppHandle;

/// Tall enough for the tallest view and its dock at the largest text size (main.ts STRIP_HEIGHT).
pub const STRIP_HEIGHT: u32 = 640;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub struct NotchEntry {
    pub display_id: String,
    pub label: String,
    pub hwnd: isize,
}

pub struct Shell {
    pub app: AppHandle,
    pub host: SharedHost,
    pub store: Arc<Store>,
    pub companions: companion_store::CompanionStore,
    /// One notch per display it sits on.
    pub notches: Mutex<Vec<NotchEntry>>,
    /// Per notch label: every rectangle (page coordinates) that takes clicks.
    pub bounds: Mutex<HashMap<String, Vec<Rect>>>,
    /// Per notch label: the page zoom set by the text size.
    pub zoom: Mutex<HashMap<String, f64>>,
    pub hidden: AtomicBool,
    /// Notch windows whose Glass backdrop is live.
    pub glass_on: Mutex<HashSet<String>>,
    pub next_label: AtomicU32,
}

static SHELL: OnceLock<Shell> = OnceLock::new();

pub fn sh() -> &'static Shell {
    SHELL.get().expect("shell::init has not run")
}

/// Called first thing in `setup`, before any channel is registered.
pub fn init(app: AppHandle, host: SharedHost, store: Arc<Store>) {
    let hidden = settings(&store).get("notchHidden") == Some(&Value::Bool(true));
    let companions = companion_store::CompanionStore::new(host.user_data_dir());
    let _ = SHELL.set(Shell {
        app,
        host,
        store,
        companions,
        notches: Mutex::new(Vec::new()),
        bounds: Mutex::new(HashMap::new()),
        zoom: Mutex::new(HashMap::new()),
        hidden: AtomicBool::new(hidden),
        glass_on: Mutex::new(HashSet::new()),
        next_label: AtomicU32::new(0),
    });
}

/// The `settings` object of the store (empty when unset).
pub fn settings(store: &Store) -> serde_json::Map<String, Value> {
    store.get("settings").as_object().cloned().unwrap_or_default()
}

pub fn current_settings() -> serde_json::Map<String, Value> {
    settings(&sh().store)
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    notch::register(r);
    display::register(r);
    settings_window::register(r);
    companion::register(r);
    updater::register(r);
    app_ipc::register(r);
}

/// Called after `store:set settings`: re-apply display sync, fullscreen state, shortcut, text scale, content protection.
pub fn on_settings_changed() {
    display::sync_async();
    fullscreen::check_and_apply();
    app_ipc::apply_content_protection();
    shortcut::apply();
    textscale::apply();
}

pub fn start(app: &tauri::AppHandle, _host: SharedHost) -> tauri::Result<()> {
    updater::start();
    // Boots into the native pill: the webview (and the browser behind it) starts on first use.
    native::start_asleep();
    tray::create(app)?;
    visibility::apply();
    shortcut::apply();
    textscale::start();
    notch::start_hit_test();
    fullscreen::start_after_paint();
    Ok(())
}

/// Closing everything: what `window-all-closed` stopped.
pub fn stop() {
    crate::wiring::stop();
    sh().store.flush();
    fullscreen::stop_watch();
    native::stop();
    shortcut::stop();
    tray::destroy();
}
