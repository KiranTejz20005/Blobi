//! Windows, tray, hotkeys, fullscreen tuck: owned by the "Shell & windows" workstream.
use blobi_core::{Router, SharedHost, Store};
use std::sync::Arc;
use tauri::{AppHandle, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

/// Tall enough for the tallest view and its dock at the largest text size (main.ts STRIP_HEIGHT).
const STRIP_HEIGHT: u32 = 640;

pub fn register(_r: &mut Router, _host: SharedHost, _store: Arc<Store>) {}

/// Called after `store:set settings`: re-apply display sync, fullscreen state, shortcut, text scale, content protection.
pub fn on_settings_changed() {}

pub fn start(app: &AppHandle, _host: SharedHost) -> tauri::Result<()> {
    let monitor = app.primary_monitor()?.expect("a display");
    let pos = monitor.position();
    let size = monitor.size();
    let win = WebviewWindowBuilder::new(app, "notch-0", WebviewUrl::App("home/".into()))
        .title("Blobi")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(true)
        .build()?;
    win.set_size(PhysicalSize::new(size.width, STRIP_HEIGHT))?;
    win.set_position(PhysicalPosition::new(pos.x, pos.y))?;
    Ok(())
}
